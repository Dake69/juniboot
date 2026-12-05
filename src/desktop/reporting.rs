use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use reqwest::blocking::Client;
use reqwest::header::{AUTHORIZATION, HeaderValue};
use reqwest::{StatusCode, Url, redirect};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Config {
    pub url: String,
    pub ingest_token: String,
    #[serde(default)]
    pub forward_events: bool,
}

pub(super) struct Relay {
    directory: PathBuf,
    pub forward_events: bool,
}

impl Relay {
    pub(super) fn start(root: &Path, config: Config) -> Result<Self> {
        let url = endpoint(&config.url)?;
        let token = config.ingest_token.trim();
        ensure!(
            token.len() >= 32
                && token
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')),
            "The reporting token must be a URL-safe secret with at least 32 characters"
        );
        let mut authorization = HeaderValue::from_str(&format!("Bearer {token}"))?;
        authorization.set_sensitive(true);
        let hash = format!("{:x}", Sha256::digest(url.as_str().as_bytes()));
        let directory = root.join("support-outbox").join(hash);
        let outbox = directory.clone();
        std::thread::Builder::new()
            .name("juniboot-reporting".into())
            .spawn(move || {
                let Ok(client) = Client::builder()
                    .no_proxy()
                    .timeout(Duration::from_secs(8))
                    .redirect(redirect::Policy::none())
                    .build()
                else {
                    eprintln!("[Juniboot] The support connection could not be initialized");
                    return;
                };
                loop {
                    let wait = if flush(&outbox, &url, &authorization, &client).is_ok() {
                        2
                    } else {
                        15
                    };
                    std::thread::sleep(Duration::from_secs(wait));
                }
            })?;
        Ok(Self {
            directory,
            forward_events: config.forward_events,
        })
    }

    pub(super) fn queue(&self, route: &str, id: Uuid, timestamp: u64, data: &Value) -> Result<()> {
        fs::create_dir_all(&self.directory)?;
        let mut temporary = tempfile::NamedTempFile::new_in(&self.directory)?;
        serde_json::to_writer(&mut temporary, data)?;
        temporary.flush()?;
        temporary.persist(
            self.directory
                .join(format!("{timestamp:013}-{route}-{id}.json")),
        )?;
        Ok(())
    }
}

fn endpoint(input: &str) -> Result<Url> {
    let mut url = Url::parse(input.trim())
        .ok()
        .context("Invalid reporting URL")?;
    ensure!(
        url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && (url.scheme() == "https"
                || (url.scheme() == "http"
                    && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))),
        "Reporting requires HTTPS or a local loopback address"
    );
    if !url.path().ends_with('/') {
        url.set_path(&format!("{}/", url.path()));
    }
    Ok(url)
}

fn flush(outbox: &Path, base: &Url, authorization: &HeaderValue, client: &Client) -> Result<()> {
    let entries = match fs::read_dir(outbox) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file() && entry.path().extension().is_some_and(|ext| ext == "json")
        {
            paths.push(entry.path());
        }
    }
    paths.sort_unstable();
    for path in paths.into_iter().take(32) {
        let route = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.split('-').nth(1));
        let api = match route {
            Some("events") => "v1/events",
            Some("support") => "v1/support",
            _ => continue,
        };
        let mut body = Vec::new();
        File::open(&path)?.take(16385).read_to_end(&mut body)?;
        if body.len() > 16384 {
            fs::rename(&path, path.with_extension("rejected"))?;
            continue;
        }
        let response = client
            .post(base.join(api)?)
            .header(AUTHORIZATION, authorization.clone())
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .map_err(reqwest::Error::without_url)?;
        match response.status() {
            status if status.is_success() => fs::remove_file(path)?,
            StatusCode::BAD_REQUEST
            | StatusCode::PAYLOAD_TOO_LARGE
            | StatusCode::UNPROCESSABLE_ENTITY => {
                fs::rename(&path, path.with_extension("rejected"))?;
            }
            status => anyhow::bail!("Support server returned HTTP {status}"),
        }
    }
    Ok(())
}
