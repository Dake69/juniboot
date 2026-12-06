use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::header::HeaderValue;
use reqwest::{StatusCode, Url, redirect};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{
    catalog::NexusSource,
    packages::{ArchiveBudget, ImportSource, MAX_ARCHIVE_SIZE},
};

mod browse;
mod updates;
pub(super) use browse::{BrowsePage, BrowseSort, search};
pub(super) use updates::{UpdateReport, check_updates, compare_versions};

const GAME: &str = "stardewvalley";
const GAME_ID: u32 = 1303;
const SMAPI_MOD_ID: u32 = 2400;
const API: &str = "https://api.nexusmods.com";
const USER_AGENT: &str = concat!("Juniboot/", env!("CARGO_PKG_VERSION"));
const MAX_METADATA: u64 = 16 * 1024 * 1024;
const COLLECTION_QUERY: &str = "
    query JunibootCollection($slug: String!, $revision: Int, $domain: String!) {
      collectionRevision(slug: $slug, revision: $revision, domainName: $domain) {
        revisionNumber
        assetsSizeBytes
        collection { name }
        externalResources { optional }
        modFiles { gameId fileId optional file { modId version } }
      }
    }";

enum Target {
    Mod {
        id: u32,
        file: Option<u32>,
        ticket: Option<Ticket>,
    },
    Collection {
        slug: String,
        revision: Option<i32>,
    },
}

struct Ticket {
    key: String,
    expires: u64,
}

impl Target {
    fn parse(input: &str) -> Result<Self> {
        let url = Url::parse(input.trim()).context("Enter a Nexus Mods or nxm:// link")?;
        ensure!(
            url.username().is_empty() && url.password().is_none() && url.port().is_none(),
            "Enter a standard Nexus Mods link"
        );
        let mut segments: Vec<_> = url.path().trim_matches('/').split('/').collect();
        let manager = url.scheme() == "nxm" && url.host_str() == Some(GAME);
        if !manager {
            ensure!(
                url.scheme() == "https"
                    && matches!(
                        url.host_str(),
                        Some("www.nexusmods.com" | "next.nexusmods.com" | "nexusmods.com")
                    ),
                "Enter a link from Nexus Mods for Stardew Valley"
            );
            if segments.first() == Some(&"games") {
                segments.remove(0);
            }
            ensure!(
                segments.first() == Some(&GAME),
                "Choose a Stardew Valley mod or collection"
            );
            segments.remove(0);
        }
        let query = |field: &str| {
            url.query_pairs()
                .find(|(key, _)| key == field)
                .map(|(_, value)| value.into_owned())
        };
        match segments.as_slice() {
            ["mods", id, "files", file] if manager => {
                let ticket = match (query("key"), query("expires")) {
                    (Some(key), Some(expires)) if !key.is_empty() => Some(Ticket {
                        key,
                        expires: positive(&expires)?,
                    }),
                    (None, None) => None,
                    _ => bail!(
                        "This manager link is incomplete. Request a fresh link on Nexus Mods."
                    ),
                };
                Ok(Self::Mod {
                    id: positive(id)?,
                    file: Some(positive(file)?),
                    ticket,
                })
            }
            ["mods", id] if !manager => Ok(Self::Mod {
                id: positive(id)?,
                file: query("file_id").as_deref().map(positive).transpose()?,
                ticket: None,
            }),
            ["collections", slug]
            | ["collections", slug, "mods" | "about"]
            | ["collections", slug, "revisions", _]
            | ["collections", slug, "revisions", _, "mods" | "about"] => {
                ensure!(
                    !slug.is_empty()
                        && slug
                            .bytes()
                            .all(|part| part.is_ascii_alphanumeric() || part == b'-'),
                    "Invalid Nexus collection slug"
                );
                let revision = match segments.as_slice() {
                    [_, _, "revisions", revision, ..] => Some(positive(revision)?),
                    _ => query("revision").as_deref().map(positive).transpose()?,
                };
                Ok(Self::Collection {
                    slug: (*slug).to_owned(),
                    revision,
                })
            }
            _ => bail!("Choose a Nexus mod page, file, or collection revision"),
        }
    }
}

fn positive<T: std::str::FromStr + Default + PartialOrd>(value: &str) -> Result<T> {
    value
        .parse()
        .ok()
        .filter(|value| *value > T::default())
        .context("Invalid ID or revision in the Nexus link")
}

#[derive(Clone)]
pub(super) struct Nexus {
    api: Client,
    cdn: Client,
    key: Option<HeaderValue>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub(super) struct Account {
    name: String,
    is_premium: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ManagerFile {
    pub mod_id: u32,
    pub file_id: u32,
}

#[cfg(any(test, target_os = "macos"))]
pub(super) fn manager_file(link: &str) -> Option<ManagerFile> {
    if link.len() > 4096 {
        return None;
    }
    match Target::parse(link).ok()? {
        Target::Mod {
            id,
            file: Some(file),
            ticket: Some(_),
        } => Some(ManagerFile {
            mod_id: id,
            file_id: file,
        }),
        _ => None,
    }
}

#[derive(Deserialize)]
struct Files {
    files: Vec<ModFile>,
    #[serde(default)]
    file_updates: Vec<FileUpdate>,
}

#[derive(Deserialize)]
struct FileUpdate {
    old_file_id: u32,
    new_file_id: u32,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub(super) struct ModFile {
    file_id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    file_name: String,
    category_name: Option<String>,
    #[serde(default)]
    uploaded_timestamp: u64,
    size_in_bytes: Option<u64>,
    #[serde(default)]
    is_primary: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DownloadChoices {
    files: Vec<ModFile>,
    recommended_file_id: Option<u32>,
}

#[derive(Deserialize)]
struct Link {
    #[serde(rename = "URI")]
    uri: String,
}

#[derive(Deserialize)]
struct VersionLinks {
    data: VersionLinksData,
}

#[derive(Deserialize)]
struct VersionLinksData {
    links: Vec<VersionLink>,
}

#[derive(Deserialize)]
struct VersionLink {
    url: String,
}

#[derive(Deserialize)]
struct DownloadDenial {
    #[serde(rename = "type")]
    problem_type: Option<String>,
    title: Option<String>,
    detail: Option<String>,
    message: Option<String>,
}

#[derive(Deserialize)]
struct GraphResponse {
    data: Option<GraphData>,
    #[serde(default)]
    errors: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphData {
    collection_revision: Revision,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Revision {
    revision_number: i32,
    assets_size_bytes: serde_json::Value,
    collection: Collection,
    external_resources: Vec<External>,
    mod_files: Vec<RevisionFile>,
}

impl Revision {
    fn required_files(&self) -> Result<BTreeSet<(u32, u32)>> {
        ensure!(
            self.assets_size_bytes.as_u64() == Some(0)
                || self.assets_size_bytes.as_str() == Some("0"),
            "This collection includes bundled assets that require its original installer"
        );
        ensure!(
            self.external_resources
                .iter()
                .all(|resource| resource.optional),
            "This collection requires files from outside Nexus Mods"
        );
        let mut files = BTreeSet::new();
        for item in self.mod_files.iter().filter(|item| !item.optional) {
            ensure!(
                item.game_id == GAME_ID,
                "A required collection file is for a different game"
            );
            let owner = item
                .file
                .as_ref()
                .context("A required collection file is unavailable on Nexus Mods")?;
            if owner.mod_id == SMAPI_MOD_ID {
                let expected = semver::Version::parse(&owner.version)
                    .context("The collection's SMAPI version could not be verified")?;
                let bundled = semver::Version::parse(super::smapi::VERSION)?;
                ensure!(
                    bundled >= expected,
                    "The collection requires SMAPI {expected}, while Juniboot includes {bundled}"
                );
                continue;
            }
            files.insert((owner.mod_id, item.file_id));
        }
        Ok(files)
    }
}

#[derive(Deserialize)]
struct Collection {
    name: String,
}

#[derive(Deserialize)]
struct External {
    optional: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RevisionFile {
    game_id: u32,
    file_id: u32,
    optional: bool,
    file: Option<FileOwner>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileOwner {
    mod_id: u32,
    version: String,
}

impl Nexus {
    pub(super) fn connect(secret: Option<String>) -> Result<(Self, Account)> {
        let client = Self::with_credentials(secret)?;
        let account = client.read(client.api.get(format!("{API}/v1/users/validate.json")))?;
        Ok((client, account))
    }

    pub(super) fn with_credentials(secret: Option<String>) -> Result<Self> {
        let secret = secret
            .filter(|value| !value.trim().is_empty())
            .or_else(|| std::env::var(crate::launch::NEXUS_API_KEY_ENV).ok())
            .filter(|value| !value.trim().is_empty())
            .context("Enter your personal Nexus Mods API key")?;
        let mut key = HeaderValue::from_str(secret.trim()).context("Invalid Nexus Mods API key")?;
        key.set_sensitive(true);
        Self::new(Some(key))
    }

    fn new(key: Option<HeaderValue>) -> Result<Self> {
        let api = Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(45))
            .redirect(redirect::Policy::none())
            .build()?;
        let cdn = Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(60 * 60))
            .redirect(redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 || !cdn_url(attempt.url()) {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .build()?;
        Ok(Self { api, cdn, key })
    }

    fn send(&self, mut request: RequestBuilder) -> Result<Response> {
        if let Some(key) = &self.key {
            request = request.header("apikey", key);
        }
        request
            .header("Accept", "application/json")
            .header("Application-Name", "Juniboot")
            .header("Application-Version", env!("CARGO_PKG_VERSION"))
            .send()
            .map_err(reqwest::Error::without_url)
            .context("Connecting to Nexus Mods")
    }

    fn read<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T> {
        Self::metadata(self.send(request)?)
    }

    fn metadata<T: DeserializeOwned>(response: Response) -> Result<T> {
        match response.status() {
            StatusCode::UNAUTHORIZED => bail!("Nexus Mods rejected the API key"),
            StatusCode::FORBIDDEN => bail!("Nexus Mods denied access to this resource."),
            StatusCode::NOT_FOUND => {
                bail!("Nexus Mods could not find this mod, file, or collection revision")
            }
            StatusCode::GONE => {
                bail!("This download link expired. Request a fresh link on Nexus Mods.")
            }
            StatusCode::TOO_MANY_REQUESTS => {
                bail!("Nexus Mods rate limit reached. Try again after it resets.")
            }
            status if !status.is_success() => bail!("Nexus Mods returned HTTP {status}"),
            _ => {}
        }
        let mut payload = Vec::new();
        response
            .take(MAX_METADATA + 1)
            .read_to_end(&mut payload)
            .map_err(|_| anyhow::anyhow!("Could not read the Nexus Mods response"))?;
        ensure!(
            payload.len() as u64 <= MAX_METADATA,
            "Nexus Mods returned too much metadata"
        );
        serde_json::from_slice(&payload)
            .map_err(|_| anyhow::anyhow!("Nexus Mods returned unexpected metadata"))
    }

    fn releases(&self, id: u32) -> Result<Files> {
        ensure!(id > 0, "Invalid Nexus mod ID");
        let mut response: Files = self.read(
            self.api
                .get(format!("{API}/v1/games/{GAME}/mods/{id}/files.json")),
        )?;
        response.files.sort_by_key(|file| {
            let category = match file.category_name.as_deref() {
                Some("MAIN") => 0,
                Some("UPDATE" | "PATCH") => 1,
                Some("OPTIONAL") => 2,
                Some("MISCELLANEOUS") => 3,
                _ => 4,
            };
            (
                !file.is_primary,
                category,
                std::cmp::Reverse(file.uploaded_timestamp),
            )
        });
        Ok(response)
    }

    pub(super) fn files(&self, id: u32) -> Result<DownloadChoices> {
        let releases = self.releases(id)?;
        let recommended_file_id = releases.latest_main().map(|file| file.file_id);
        Ok(DownloadChoices {
            files: releases.files,
            recommended_file_id,
        })
    }

    fn main_file(&self, id: u32) -> Result<u32> {
        self.files(id)?
            .recommended_file_id
            .context("No main file was listed. Choose a file from the mod's Files tab.")
    }

    fn source(&self, id: u32, file: u32) -> NexusSource {
        let info: Result<ModFile> = self.read(
            self.api
                .get(format!("{API}/v1/games/{GAME}/mods/{id}/files/{file}.json")),
        );
        let info = info.ok();
        let main = info
            .as_ref()
            .and_then(|file| match file.category_name.as_deref() {
                Some("MAIN") => Some(true),
                Some("OPTIONAL" | "MISCELLANEOUS" | "UPDATE" | "PATCH") => Some(false),
                _ => None,
            });
        NexusSource {
            mod_id: id,
            file_id: Some(file),
            version: info
                .map(|file| file.version)
                .filter(|version| !version.is_empty()),
            main,
        }
    }

    fn download(
        &self,
        id: u32,
        file: u32,
        ticket: Option<Ticket>,
        budget: Option<&mut ArchiveBudget>,
    ) -> Result<ImportSource> {
        let response = self.download_response(id, file, ticket.as_ref())?;
        import_response(response, &|_, _| {}, budget).and_then(|source| {
            source.with_nexus(NexusSource {
                mod_id: id,
                file_id: Some(file),
                version: None,
                main: None,
            })
        })
    }

    fn download_response(&self, id: u32, file: u32, ticket: Option<&Ticket>) -> Result<Response> {
        let url = self.signed_download_url(API, id, file, ticket)?;
        let response = self
            .cdn
            .get(url)
            .send()
            .map_err(reqwest::Error::without_url)
            .context("Downloading the Nexus Mods archive")?;
        ensure!(
            response.status().is_success(),
            "Nexus Mods download returned HTTP {}",
            response.status()
        );
        Ok(response)
    }

    fn signed_download_url(
        &self,
        api: &str,
        id: u32,
        file: u32,
        ticket: Option<&Ticket>,
    ) -> Result<Url> {
        ensure!(id > 0 && file > 0, "Invalid Nexus mod or file ID");
        let selected = format!("{api}/v1/games/{GAME}/mods/{id}/files/{file}");
        let mut endpoint = Url::parse(&format!("{selected}/download_link.json"))?;
        if let Some(ticket) = ticket {
            endpoint
                .query_pairs_mut()
                .append_pair("key", &ticket.key)
                .append_pair("expires", &ticket.expires.to_string());
        }
        let response = self.send(self.api.get(endpoint))?;
        if response.status() == StatusCode::FORBIDDEN {
            check_download_denial(response)?;
            if ticket.is_some() {
                bail!(
                    "Nexus Mods rejected this download approval. Request a fresh link on Nexus Mods."
                );
            }
            // The newer endpoint can authorize publisher-enabled direct downloads. Its file ID is game-scoped.
            let metadata: ModFile = self.read(self.api.get(format!("{selected}.json")))?;
            ensure!(
                metadata.file_id == file,
                "Nexus Mods returned a different file"
            );
            let endpoint = format!("{api}/v3/games/{GAME}/mod-file-versions/{file}/download-link");
            let response = self.send(self.api.get(endpoint))?;
            match response.status() {
                StatusCode::FORBIDDEN => {
                    check_download_denial(response)?;
                    return Err(DownloadApproval.into());
                }
                StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED => {
                    return Err(DownloadApproval.into());
                }
                _ => {}
            }
            let links: VersionLinks = Self::metadata(response)?;
            return signed_cdn_link(links.data.links.into_iter().map(|link| link.url));
        }
        let links: Vec<Link> = Self::metadata(response)?;
        signed_cdn_link(links.into_iter().map(|link| link.uri))
    }

    pub(super) fn download_file(
        &self,
        id: u32,
        file: u32,
        manager_link: Option<&str>,
        destination: Option<&Path>,
        progress: impl Fn(u64, Option<u64>),
    ) -> Result<Option<ImportSource>> {
        let ticket = manager_ticket(id, file, manager_link)?;
        let response = self.download_response(id, file, ticket.as_ref())?;
        if let Some(destination) = destination {
            let parent = destination
                .parent()
                .context("Choose a folder for the download")?;
            let mut pending = tempfile::NamedTempFile::new_in(parent)?;
            save_response(response, &mut pending, None, &progress)?;
            pending
                .persist(destination)
                .context("Publishing the downloaded file")?;
            Ok(None)
        } else {
            let source = import_response(response, &progress, None)?;
            Ok(Some(source.with_nexus(self.source(id, file))?))
        }
    }

    fn collection(
        &self,
        slug: &str,
        revision: Option<i32>,
        progress: impl Fn(usize, usize),
    ) -> Result<ImportSource> {
        let response: GraphResponse = self.read(
            self.api
                .post(format!("{API}/v2/graphql"))
                .json(&serde_json::json!({
                    "query": COLLECTION_QUERY,
                    "variables": { "slug": slug, "revision": revision, "domain": GAME }
                })),
        )?;
        ensure!(
            response.errors.is_empty(),
            "Nexus Mods could not load this collection revision"
        );
        let revision = response
            .data
            .context("Nexus Mods did not return this collection")?
            .collection_revision;
        let files = revision.required_files()?;
        let total = files.len();
        let mut sources = Vec::with_capacity(total);
        let mut budget = ArchiveBudget::collection();
        for (index, (id, file)) in files.into_iter().enumerate() {
            progress(index + 1, total);
            sources.push(
                self.download(id, file, None, Some(&mut budget))
                    .with_context(|| format!("Collection file {id}/{file}"))?,
            );
        }
        ImportSource::collection(
            &revision.collection.name,
            &format!(
                "Nexus Mods collection {slug}, revision {}",
                revision.revision_number
            ),
            sources,
        )
    }
}

fn signed_cdn_link(links: impl Iterator<Item = String>) -> Result<Url> {
    links
        .filter_map(|link| Url::parse(&link).ok())
        .find(cdn_url)
        .context("Nexus Mods did not provide a valid CDN link")
}

fn check_download_denial(response: Response) -> Result<()> {
    // Both endpoints can also forbid unavailable files. Keep the provider's raw error out of the UI.
    let mut body = Vec::new();
    if response.take(16 * 1024).read_to_end(&mut body).is_ok()
        && let Ok(problem) = serde_json::from_slice::<DownloadDenial>(&body)
    {
        let restricted = [
            problem.problem_type,
            problem.title,
            problem.detail,
            problem.message,
        ]
        .into_iter()
        .flatten()
        .any(|field| {
            let field = field.to_ascii_lowercase();
            [
                "quarantin",
                "under moderation",
                "under-moderation",
                "mod unavailable",
                "file unavailable",
                "hidden mod",
                "age verification",
                "age-verification",
            ]
            .iter()
            .any(|reason| field.contains(reason))
        });
        ensure!(
            !restricted,
            "Nexus Mods marked this file as unavailable for download."
        );
    }
    Ok(())
}

fn cdn_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.domain().is_some_and(|host| {
            ["nexusmods.com", "nexus-cdn.com"].iter().any(|zone| {
                host == *zone
                    || host
                        .strip_suffix(zone)
                        .is_some_and(|label| label.ends_with('.'))
            })
        })
}

pub(super) enum LinkImport {
    Ready(ImportSource),
    NeedsApproval(ManagerFile),
}

pub(super) fn import(
    link: &str,
    nexus: &Nexus,
    collection_only: bool,
    progress: impl Fn(usize, usize),
) -> Result<LinkImport> {
    let target = Target::parse(link)?;
    match target {
        Target::Mod { id, file, ticket } => {
            ensure!(
                !collection_only,
                "Paste a Stardew Valley collection link to install a modpack"
            );
            let file = match file {
                Some(file) => file,
                None => nexus.main_file(id)?,
            };
            progress(1, 1);
            match nexus.download(id, file, ticket, None) {
                Ok(source) => Ok(LinkImport::Ready(
                    source.with_nexus(nexus.source(id, file))?,
                )),
                Err(error) if error.is::<DownloadApproval>() => {
                    Ok(LinkImport::NeedsApproval(ManagerFile {
                        mod_id: id,
                        file_id: file,
                    }))
                }
                Err(error) => Err(error),
            }
        }
        Target::Collection { slug, revision } => nexus
            .collection(&slug, revision, progress)
            .map(LinkImport::Ready),
    }
}

#[derive(Debug)]
pub(super) struct DownloadApproval;

impl std::fmt::Display for DownloadApproval {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .write_str("Approve this file on Nexus Mods and use its Mod Manager Download link.")
    }
}

impl std::error::Error for DownloadApproval {}

fn manager_ticket(id: u32, file: u32, link: Option<&str>) -> Result<Option<Ticket>> {
    let Some(link) = link else { return Ok(None) };
    match Target::parse(link)? {
        Target::Mod {
            id: linked_id,
            file: Some(linked_file),
            ticket: Some(ticket),
        } if linked_id == id && linked_file == file => Ok(Some(ticket)),
        _ => bail!("Paste a fresh Mod Manager Download link for the selected file."),
    }
}

fn save_response(
    response: Response,
    output: &mut impl Write,
    limit: Option<u64>,
    progress: &impl Fn(u64, Option<u64>),
) -> Result<()> {
    let size = response.content_length();
    ensure!(
        limit.zip(size).is_none_or(|(limit, size)| size <= limit),
        "The Nexus archive exceeds 4 GB. Use Save file to keep the original."
    );
    let mut input = response.take(limit.map_or(u64::MAX, |limit| limit + 1));
    let mut buffer = vec![0; 128 * 1024];
    let mut copied = 0;
    let mut last_update = Instant::now();
    progress(0, size);
    loop {
        let count = input
            .read(&mut buffer)
            .map_err(|_| anyhow::anyhow!("Could not read the Nexus Mods file"))?;
        if count == 0 {
            break;
        }
        copied += count as u64;
        ensure!(
            limit.is_none_or(|limit| copied <= limit),
            "The Nexus archive exceeds 4 GB. Use Save file to keep the original."
        );
        output
            .write_all(&buffer[..count])
            .context("Saving the Nexus Mods file")?;
        if last_update.elapsed() >= Duration::from_millis(250) {
            progress(copied, size);
            last_update = Instant::now();
        }
    }
    ensure!(
        copied > 0 && size.is_none_or(|size| copied == size),
        "The Nexus download was incomplete"
    );
    progress(copied, size);
    Ok(())
}

fn import_response(
    response: Response,
    progress: &impl Fn(u64, Option<u64>),
    budget: Option<&mut ArchiveBudget>,
) -> Result<ImportSource> {
    let temp = tempfile::tempdir()?;
    let pending = temp.path().join("download");
    save_response(
        response,
        &mut File::create(&pending)?,
        Some(MAX_ARCHIVE_SIZE),
        progress,
    )?;
    let mut signature = [0; 6];
    File::open(&pending)?.read_exact(&mut signature).context(
        "The Nexus file is not a ZIP or 7z archive. Use Save file to keep the original.",
    )?;
    let extension = match &signature {
        b"7z\xbc\xaf\x27\x1c" => "7z",
        bytes if bytes.starts_with(b"PK\x03\x04") => "zip",
        _ => {
            bail!("The Nexus file is not a ZIP or 7z archive. Use Save file to keep the original.")
        }
    };
    let archive = temp.path().join(format!("download.{extension}"));
    fs::rename(&pending, &archive)?;
    match budget {
        Some(budget) => ImportSource::read_with_budget(&archive, budget),
        None => ImportSource::read(&archive),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_publisher_enabled_downloads_through_v3_without_browser_approval() -> Result<()> {
        use std::{
            io::{BufRead, BufReader},
            net::TcpListener,
        };

        fn fixture(routes: Vec<(&'static str, u16, &'static str)>) -> Result<Url> {
            let listener = TcpListener::bind("127.0.0.1:0")?;
            listener.set_nonblocking(true)?;
            let address = listener.local_addr()?;
            let server = std::thread::spawn(move || -> Result<()> {
                for (path, status, body) in routes {
                    let start = Instant::now();
                    let mut stream = loop {
                        match listener.accept() {
                            Ok((stream, _)) => break stream,
                            Err(error)
                                if error.kind() == std::io::ErrorKind::WouldBlock
                                    && start.elapsed() < Duration::from_secs(3) =>
                            {
                                std::thread::sleep(Duration::from_millis(5));
                            }
                            Err(error) => {
                                return Err(error)
                                    .context("waiting for the next Nexus fixture request");
                            }
                        }
                    };
                    stream.set_nonblocking(false)?;
                    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
                    let mut request = BufReader::new(&stream);
                    let mut line = String::new();
                    request.read_line(&mut line)?;
                    assert_eq!(line.trim_end(), format!("GET {path} HTTP/1.1"));
                    let mut authorized = false;
                    loop {
                        line.clear();
                        if request.read_line(&mut line)? == 0 || line == "\r\n" {
                            break;
                        }
                        authorized |= line.trim_end() == "apikey: fixture";
                    }
                    assert!(authorized);
                    write!(
                        stream,
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )?;
                }
                Ok(())
            });
            let client = Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(3))
                .build()?;
            let nexus = Nexus {
                api: client.clone(),
                cdn: client,
                key: Some(HeaderValue::from_static("fixture")),
            };
            let result = nexus.signed_download_url(&format!("http://{address}"), 3753, 10, None);
            server.join().unwrap()?;
            result
        }

        const DIRECT: &str = "/v1/games/stardewvalley/mods/3753/files/10/download_link.json";
        const FILE: &str = "/v1/games/stardewvalley/mods/3753/files/10.json";
        const PUBLISHER: &str = "/v3/games/stardewvalley/mod-file-versions/10/download-link";
        let legacy = fixture(vec![(
            DIRECT,
            200,
            r#"[{"URI":"https://cf-files.nexusmods.com/file.zip"}]"#,
        )])?;
        assert_eq!(legacy.host_str(), Some("cf-files.nexusmods.com"));

        let requests = |status, body| {
            vec![
                (
                    DIRECT,
                    403,
                    r#"{"message":"Premium or site approval required"}"#,
                ),
                (FILE, 200, r#"{"file_id":10}"#),
                (PUBLISHER, status, body),
            ]
        };
        let direct = fixture(requests(
            200,
            r#"{"data":{"links":[{"url":"https://nexusmods.com.example.com/file.zip"},{"url":"https://cf-files.nexusmods.com/file.zip"}]}}"#,
        ))?;
        assert_eq!(direct.host_str(), Some("cf-files.nexusmods.com"));
        assert!(
            fixture(requests(403, r#"{"detail":"A download key is required"}"#))
                .unwrap_err()
                .is::<DownloadApproval>()
        );
        assert!(
            !fixture(requests(403, r#"{"detail":"The file is quarantined"}"#))
                .unwrap_err()
                .is::<DownloadApproval>()
        );
        assert!(
            !fixture(requests(429, "{}"))
                .unwrap_err()
                .is::<DownloadApproval>()
        );
        Ok(())
    }

    #[test]
    fn streams_download_and_rejects_an_incomplete_response() -> Result<()> {
        use std::{cell::Cell, net::TcpListener};

        fn response(length: usize) -> Result<Response> {
            let listener = TcpListener::bind("127.0.0.1:0")?;
            let address = listener.local_addr()?;
            let server = std::thread::spawn(move || -> std::io::Result<()> {
                let (mut client, _) = listener.accept()?;
                let mut request = [0; 1024];
                let _ = client.read(&mut request)?;
                write!(
                    client,
                    "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\nABC"
                )
            });
            let response = Client::builder()
                .no_proxy()
                .build()?
                .get(format!("http://{address}"))
                .send();
            server.join().unwrap()?;
            Ok(response?)
        }

        let last = Cell::new(0);
        let mut output = Vec::new();
        save_response(response(3)?, &mut output, None, &|bytes, _| last.set(bytes))?;
        assert_eq!(output, b"ABC");
        assert_eq!(last.get(), 3);
        assert!(save_response(response(3)?, &mut Vec::new(), Some(2), &|_, _| {}).is_err());
        assert!(save_response(response(4)?, &mut Vec::new(), None, &|_, _| {}).is_err());
        Ok(())
    }

    #[test]
    fn accepts_manager_approval_only_for_the_selected_file() -> Result<()> {
        let link = "nxm://stardewvalley/mods/3753/files/555?key=fixture&expires=1000";
        let received = manager_file(link).expect("Stardew manager link");
        assert_eq!((received.mod_id, received.file_id), (3753, 555));
        assert!(manager_ticket(3753, 555, Some(link))?.is_some());
        assert!(manager_ticket(3753, 556, Some(link)).is_err());
        assert!(manager_ticket(3754, 555, Some(link)).is_err());
        assert!(
            manager_file("https://www.nexusmods.com/stardewvalley/mods/3753?file_id=555").is_none()
        );
        assert!(
            manager_file("nxm://skyrim/mods/3753/files/555?key=fixture&expires=1000").is_none()
        );
        Ok(())
    }

    #[test]
    fn collection_installer_rejects_a_standalone_mod_link() -> Result<()> {
        let client = Nexus::new(None)?;
        let error = import(
            "https://www.nexusmods.com/stardewvalley/mods/3753?file_id=123",
            &client,
            true,
            |_, _| panic!("a standalone mod must not start downloading"),
        )
        .err()
        .context("expected a collection link error")?;
        assert!(
            error
                .to_string()
                .contains("collection link to install a modpack")
        );
        Ok(())
    }

    #[test]
    fn parses_official_mod_and_collection_links() -> Result<()> {
        let mod_page =
            Target::parse("https://www.nexusmods.com/stardewvalley/mods/3753?file_id=123")?;
        assert!(matches!(
            mod_page,
            Target::Mod {
                id: 3753,
                file: Some(123),
                ticket: None
            }
        ));
        let manager =
            Target::parse("nxm://stardewvalley/mods/3753/files/123?key=a%2Bb&expires=1000")?;
        assert!(matches!(manager, Target::Mod { id: 3753, file: Some(123),
            ticket: Some(Ticket { key, expires: 1000 }) } if key == "a+b"));
        let collection = Target::parse(
            "https://www.nexusmods.com/games/stardewvalley/collections/test-7/revisions/3/mods",
        )?;
        assert!(
            matches!(collection, Target::Collection { slug, revision: Some(3) } if slug == "test-7")
        );
        assert!(Target::parse("https://www.nexusmods.com/skyrim/mods/3753").is_err());
        assert!(Target::parse("nxm://stardewvalley/mods/3753/files/123?key=incomplete").is_err());
        assert!(!cdn_url(&Url::parse(
            "https://nexusmods.com.example.org/download"
        )?));
        assert!(cdn_url(&Url::parse(
            "https://cf-files.nexusmods.com/download"
        )?));
        Ok(())
    }

    #[test]
    fn collection_preserves_pinned_files_and_bundled_smapi() -> Result<()> {
        let mut collection: Revision = serde_json::from_value(serde_json::json!({
            "revisionNumber": 5,
            "assetsSizeBytes": "0",
            "collection": { "name": "Test" },
            "externalResources": [],
            "modFiles": [
                { "gameId": GAME_ID, "fileId": 113, "optional": false,
                    "file": { "modId": SMAPI_MOD_ID, "version": super::super::smapi::VERSION }},
                { "gameId": GAME_ID, "fileId": 230, "optional": false,
                    "file": { "modId": 3753, "version": "1.15.11" }},
                { "gameId": GAME_ID, "fileId": 252, "optional": true, "file": null }
            ]
        }))?;
        assert_eq!(collection.required_files()?, BTreeSet::from([(3753, 230)]));
        collection
            .external_resources
            .push(External { optional: false });
        assert!(collection.required_files().is_err());
        Ok(())
    }
}
