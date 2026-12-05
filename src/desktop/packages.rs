use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zip::write::SimpleFileOptions;

use super::catalog::{Catalog, EditProfile, InstalledMod, NexusSource, Profile, Runtime};

const PACK_MANIFEST: &str = "juniboot-pack.json";
const MAX_ENTRIES: usize = 50_000;
pub(super) const MAX_ARCHIVE_SIZE: u64 = 4 * 1024 * 1024 * 1024;
const MAX_MANIFEST_SIZE: u64 = 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct PackManifest {
    schema: u32,
    name: String,
    description: String,
    runtime: Runtime,
    #[serde(default)]
    isolated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SmapiManifest {
    #[serde(
        rename = "UniqueID",
        alias = "UniqueId",
        alias = "uniqueID",
        alias = "uniqueId"
    )]
    id: String,
    #[serde(alias = "name")]
    name: String,
    #[serde(alias = "version")]
    version: String,
    #[serde(alias = "description")]
    description: Option<String>,
    #[serde(alias = "author")]
    author: Option<String>,
    #[serde(default, alias = "updateKeys")]
    update_keys: Option<Vec<String>>,
}

pub struct ImportSource {
    items: Vec<(PathBuf, InstalledMod)>,
    manifest: Option<PackManifest>,
    label: String,
    _extract: Vec<tempfile::TempDir>,
}

impl ImportSource {
    pub(super) fn with_nexus(mut self, source: NexusSource) -> Self {
        for (_, item) in &mut self.items {
            item.nexus = Some(source.clone());
        }
        self
    }

    pub fn read(path: &Path) -> Result<Self> {
        let path = path.canonicalize().context("Opening the mod source")?;
        let label = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Imported modpack")
            .to_owned();
        let extract = if path.is_dir() {
            None
        } else {
            let directory = tempfile::Builder::new()
                .prefix("juniboot-import-")
                .tempdir()?;
            let extension = path.extension().and_then(|value| value.to_str());
            match extension.map(str::to_ascii_lowercase).as_deref() {
                Some("zip") => extract_zip(&path, directory.path())?,
                Some("7z") => extract_7z(&path, directory.path())?,
                _ => bail!("Choose a folder, ZIP or 7z archive"),
            }
            Some(directory)
        };
        let root = extract
            .as_ref()
            .map_or(path.as_path(), tempfile::TempDir::path);
        let root = root.canonicalize()?;
        let manifest_path = root.join(PACK_MANIFEST);
        let manifest = if manifest_path.is_file() {
            let meta: PackManifest = read_json(&manifest_path)?;
            ensure!(
                meta.schema == 1,
                "This modpack format version is unsupported"
            );
            Some(meta)
        } else {
            None
        };
        let items = find_packages(&root)?;
        ensure!(
            !items.is_empty() || manifest.is_some(),
            "No juniboot.json or manifest.json packages were found"
        );
        Ok(Self {
            items,
            manifest,
            label,
            _extract: extract.into_iter().collect(),
        })
    }

    pub(super) fn collection(name: &str, description: &str, sources: Vec<Self>) -> Result<Self> {
        let mut items = Vec::new();
        let mut extracts = Vec::new();
        for source in sources {
            items.extend(source.items);
            extracts.extend(source._extract);
        }
        let runtime = items
            .first()
            .context("The collection has no mod packages")?
            .1
            .runtime;
        Ok(Self {
            items,
            manifest: Some(PackManifest {
                schema: 1,
                name: name.trim().chars().take(70).collect(),
                description: description.chars().take(240).collect(),
                runtime,
                isolated: false,
            }),
            label: String::new(),
            _extract: extracts,
        })
    }

    pub fn install(
        self,
        root: &Path,
        catalog: &mut Catalog,
        as_pack: bool,
    ) -> Result<(usize, Option<Profile>)> {
        self.install_with(root, catalog, as_pack, |_, _| Ok(()))
    }

    pub(super) fn install_with(
        self,
        root: &Path,
        catalog: &mut Catalog,
        as_pack: bool,
        apply: impl FnOnce(&mut Catalog, &[Uuid]) -> Result<()>,
    ) -> Result<(usize, Option<Profile>)> {
        let library = root.join("library");
        fs::create_dir_all(&library)?;
        let staging = tempfile::tempdir_in(&library)?;
        let mut added = Vec::new();
        let mut enabled = Vec::new();
        let runtime = self
            .manifest
            .as_ref()
            .map(|meta| meta.runtime)
            .or_else(|| self.items.first().map(|(_, item)| item.runtime))
            .unwrap_or_default();
        let make_pack = as_pack || self.manifest.is_some();
        for (directory, item) in self.items {
            ensure!(
                !make_pack || runtime.accepts(item.runtime),
                "All packages in a modpack must use the same loader"
            );
            let same = catalog.mods.iter().find(|previous| {
                previous.runtime == item.runtime
                    && previous.id.eq_ignore_ascii_case(&item.id)
                    && previous.version == item.version
                    && item
                        .nexus
                        .as_ref()
                        .filter(|source| source.file_id.is_some())
                        .is_none_or(|source| {
                            previous.nexus.as_ref().is_some_and(|existing| {
                                existing.mod_id == source.mod_id
                                    && existing.file_id == source.file_id
                            })
                        })
            });
            let key = if let Some(previous) = same {
                previous.key
            } else {
                copy_tree(&directory, &staging.path().join(item.key.to_string()))?;
                let key = item.key;
                added.push(key);
                catalog.mods.push(item);
                key
            };
            if !enabled.contains(&key) {
                enabled.push(key);
            }
        }
        let profile = if make_pack {
            let (name, description, isolated) = self.manifest.map_or_else(
                || (self.label.chars().take(70).collect(), String::new(), false),
                |meta| (meta.name, meta.description, meta.isolated),
            );
            let profile = catalog.save_profile(EditProfile {
                key: None,
                name,
                description,
                runtime,
                enabled: enabled.clone(),
                isolated,
            })?;
            catalog.active = Some(profile.key);
            Some(profile)
        } else {
            None
        };
        apply(catalog, &enabled)?;
        let mut installed = Vec::new();
        let result = (|| -> Result<()> {
            for key in &added {
                let dest = library.join(key.to_string());
                fs::rename(staging.path().join(key.to_string()), &dest)?;
                installed.push(dest);
            }
            catalog.write(root)
        })();
        if result.is_err() {
            for dest in installed {
                let _ = fs::remove_dir_all(dest);
            }
        }
        result?;
        Ok((added.len(), profile))
    }
}

pub fn export(root: &Path, catalog: &Catalog, profile: &Profile, path: &Path) -> Result<()> {
    let parent = path.parent().context("Choose a folder for the archive")?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut zip = zip::ZipWriter::new(temp.as_file_mut());
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(PACK_MANIFEST, options)?;
        serde_json::to_writer_pretty(
            &mut zip,
            &PackManifest {
                schema: 1,
                name: profile.name.clone(),
                description: profile.description.clone(),
                runtime: profile.runtime,
                isolated: profile.isolated,
            },
        )?;
        for item in catalog.selected_mods(profile)? {
            let package = root.join("library").join(item.key.to_string());
            for file in regular_files(&package)? {
                let relative = file
                    .strip_prefix(&package)?
                    .components()
                    .map(|part| {
                        part.as_os_str()
                            .to_str()
                            .context("File names must use UTF-8")
                    })
                    .collect::<Result<Vec<_>>>()?
                    .join("/");
                zip.start_file(format!("mods/{}/{relative}", item.key), options)?;
                io::copy(&mut File::open(file)?, &mut zip)?;
            }
        }
        zip.finish()?;
    }
    temp.persist(path)?;
    Ok(())
}

pub fn stage_profile(root: &Path, catalog: &Catalog, profile: &Profile) -> Result<PathBuf> {
    let shelf = root
        .join("profiles")
        .join(profile.key.to_string())
        .join("packages");
    let active = shelf.join("enabled");
    let inactive = shelf.join("disabled");
    fs::create_dir_all(&active)?;
    fs::create_dir_all(&inactive)?;
    let selected = catalog.selected_mods(profile)?;
    let selected_keys: std::collections::HashSet<_> =
        selected.iter().map(|item| item.key).collect();
    let mut previous_configs = std::collections::HashMap::new();
    let mut retiring = Vec::new();
    for entry in fs::read_dir(&active)? {
        let entry = entry?;
        let name = entry.file_name();
        let key = name.to_str().and_then(|name| Uuid::parse_str(name).ok());
        if let Some(key) = key.filter(|key| !selected_keys.contains(key)) {
            let current = entry.path();
            let config = current.join("config.json");
            if let Some(item) = catalog
                .mods
                .iter()
                .find(|item| item.key == key && item.runtime == Runtime::Smapi)
                && config
                    .symlink_metadata()
                    .is_ok_and(|metadata| metadata.is_file())
            {
                previous_configs.insert(item.id.to_ascii_lowercase(), config);
            }
            retiring.push((current, inactive.join(name)));
        }
    }
    let mut activating = Vec::new();
    for item in selected {
        let name = item.key.to_string();
        let target = active.join(&name);
        if target.is_dir() {
            continue;
        }
        let saved = inactive.join(&name);
        if !saved.is_dir() {
            let pending = tempfile::tempdir_in(&shelf)?;
            let directory = pending.path().join("package");
            copy_tree(&root.join("library").join(&name), &directory)?;
            if item.runtime == Runtime::Smapi
                && let Some(config) = previous_configs.get(&item.id.to_ascii_lowercase())
            {
                fs::copy(config, directory.join("config.json"))
                    .context("Carrying over the mod's profile config")?;
            }
            fs::rename(directory, &saved)?;
        }
        activating.push((saved, target));
    }
    for (from, to) in retiring.into_iter().chain(activating) {
        fs::rename(from, to)?;
    }
    Ok(active)
}

pub(super) fn apply_nexus_update(
    root: &Path,
    catalog: &mut Catalog,
    imported: &[Uuid],
    old_key: Uuid,
    profile_key: Option<Uuid>,
    expected_source: &NexusSource,
) -> Result<()> {
    let old = catalog
        .mods
        .iter()
        .find(|item| item.key == old_key)
        .context("The installed mod was removed")?;
    ensure!(
        installed_nexus(root, old).as_ref() == Some(expected_source),
        "The installed mod changed. Check for updates again."
    );
    let safe_replacement = |item: &InstalledMod| -> Result<Uuid> {
        let mut candidates = catalog.mods.iter().filter(|candidate| {
            imported.contains(&candidate.key)
                && candidate.runtime == item.runtime
                && candidate.id.eq_ignore_ascii_case(&item.id)
        });
        let next = candidates
            .next()
            .with_context(|| format!("This Nexus file does not contain {}", item.name))?;
        ensure!(
            candidates.next().is_none(),
            "The Nexus file contains multiple versions of {}",
            item.name
        );
        ensure!(
            next.version == item.version
                || super::nexus::compare_versions(&next.version, &item.version)
                    == Some(std::cmp::Ordering::Greater),
            "The Nexus file would replace {} with an older or unrecognized version",
            item.name
        );
        Ok(next.key)
    };
    safe_replacement(old)?;
    let Some(profile_key) = profile_key else {
        return Ok(());
    };
    let profile = catalog.profile(profile_key)?;
    ensure!(
        profile.enabled.contains(&old_key),
        "The selected modpack changed. Check for updates again."
    );
    let mut updated = profile.clone();
    for key in &mut updated.enabled {
        let item = catalog
            .mods
            .iter()
            .find(|item| item.key == *key)
            .context("A mod is missing from the library")?;
        let same_release = installed_nexus(root, item).as_ref().is_some_and(|source| {
            source.mod_id == expected_source.mod_id
                && source.file_id == expected_source.file_id
                && (source.file_id.is_some() || item.version == old.version)
        });
        if same_release {
            *key = safe_replacement(item)?;
        }
    }
    catalog.selected_mods(&updated)?;
    *catalog
        .profiles
        .iter_mut()
        .find(|profile| profile.key == profile_key)
        .context("Modpack not found")? = updated;
    Ok(())
}

fn find_packages(root: &Path) -> Result<Vec<(PathBuf, InstalledMod)>> {
    let mut stack = vec![root.to_path_buf()];
    let mut result = Vec::new();
    while let Some(directory) = stack.pop() {
        let native = directory.join(crate::mods::MANIFEST);
        let smapi = directory.join("manifest.json");
        if native.is_file() {
            ensure!(
                native.symlink_metadata()?.is_file(),
                "The manifest is a symbolic link"
            );
            let (id, version, name, description, author) = crate::mods::package_info(&directory)
                .with_context(|| format!("Reading manifest {}", native.display()))?;
            let name = if name.trim().is_empty() {
                id.clone()
            } else {
                name
            };
            result.push((
                directory,
                InstalledMod {
                    key: Uuid::new_v4(),
                    id,
                    name,
                    description,
                    author,
                    version,
                    runtime: Runtime::Juniboot,
                    nexus: manifest_nexus(&native),
                },
            ));
        } else if smapi.is_file() {
            ensure!(
                smapi.symlink_metadata()?.is_file(),
                "The manifest is a symbolic link"
            );
            let manifest: SmapiManifest = read_mod_manifest(&smapi)?;
            let nexus = update_keys_nexus(manifest.update_keys.as_deref().unwrap_or(&[]));
            ensure!(
                !manifest.id.trim().is_empty()
                    && !manifest.name.trim().is_empty()
                    && !manifest.version.trim().is_empty(),
                "SMAPI mods require UniqueID, Name, and Version"
            );
            result.push((
                directory,
                InstalledMod {
                    key: Uuid::new_v4(),
                    id: manifest.id,
                    name: manifest.name,
                    description: manifest.description.unwrap_or_default(),
                    author: manifest.author.unwrap_or_default(),
                    version: manifest.version,
                    runtime: Runtime::Smapi,
                    nexus,
                },
            ));
        } else {
            stack.extend(directories(&directory)?.into_iter().rev());
        }
    }
    Ok(result)
}

fn manifest_nexus(path: &Path) -> Option<NexusSource> {
    #[derive(Deserialize)]
    struct UpdateKeys {
        #[serde(rename = "UpdateKeys", alias = "updateKeys", default)]
        keys: Option<Vec<String>>,
    }
    let data: UpdateKeys = read_mod_manifest(path).ok()?;
    update_keys_nexus(data.keys.as_deref().unwrap_or(&[]))
}

fn update_keys_nexus(keys: &[String]) -> Option<NexusSource> {
    let mut ids = keys.iter().filter_map(|key| {
        let (site, id) = key.trim().split_once(':')?;
        site.eq_ignore_ascii_case("Nexus")
            .then_some(id.trim())?
            .parse::<u32>()
            .ok()
            .filter(|id| *id != 0)
    });
    let mod_id = ids.next()?;
    ids.all(|id| id == mod_id).then_some(NexusSource {
        mod_id,
        file_id: None,
        version: None,
        main: None,
    })
}

pub(super) fn installed_nexus(root: &Path, item: &InstalledMod) -> Option<NexusSource> {
    if let Some(source) = &item.nexus {
        return Some(source.clone());
    }
    let manifest = match item.runtime {
        Runtime::Juniboot => crate::mods::MANIFEST,
        Runtime::Smapi => "manifest.json",
        Runtime::Compatible => return None,
    };
    manifest_nexus(
        &root
            .join("library")
            .join(item.key.to_string())
            .join(manifest),
    )
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&manifest_bytes(path)?)
        .with_context(|| format!("Reading {}", path.display()))
}

fn read_mod_manifest<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = manifest_bytes(path)?;
    // Parse nested fields before deserialization so the lenient parser also reads fields we skip.
    serde_json_lenient::from_slice::<serde_json_lenient::Value>(&bytes)
        .and_then(serde_json_lenient::from_value)
        .with_context(|| format!("Reading {}", path.display()))
}

fn manifest_bytes(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_MANIFEST_SIZE + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_MANIFEST_SIZE,
        "The manifest exceeds the size limit"
    );
    if bytes.starts_with(b"\xef\xbb\xbf") {
        bytes.drain(..3);
    }
    Ok(bytes)
}

fn ignored(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy();
    name.starts_with('.') || name == "__MACOSX"
}

fn directories(root: &Path) -> Result<Vec<PathBuf>> {
    let mut children = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !ignored(&entry.file_name()) && entry.file_type()?.is_dir() {
            children.push(entry.path());
        }
    }
    children.sort_unstable();
    Ok(children)
}

fn regular_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            if ignored(&entry.file_name()) {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() {
                files.push(entry.path());
            } else {
                bail!(
                    "Symbolic link or unsupported file: {}",
                    entry.path().display()
                );
            }
        }
    }
    files.sort_unstable();
    Ok(files)
}

fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    for file in regular_files(source)? {
        let to = target.join(file.strip_prefix(source)?);
        let parent = to.parent().context("Invalid package path")?;
        fs::create_dir_all(parent)?;
        fs::copy(&file, &to).with_context(|| format!("Copying {}", file.display()))?;
    }
    Ok(())
}

fn extract_zip(source: &Path, destination: &Path) -> Result<()> {
    unpack_zip(File::open(source)?, destination, |_| true)
}

fn extract_7z(source: &Path, destination: &Path) -> Result<()> {
    let mut archive = sevenz_rust2::ArchiveReader::new_with_memory_limit(
        File::open(source)?,
        sevenz_rust2::Password::empty(),
        256 * 1024,
    )
    .context("Reading the 7z archive")?;
    archive.set_thread_count(1);
    let entries = &archive.archive().files;
    ensure!(
        entries.len() <= MAX_ENTRIES,
        "The 7z archive contains too many files"
    );
    let mut size = 0u64;
    for entry in entries {
        sevenz_path(entry.name())?;
        let attributes = entry.windows_attributes();
        ensure!(
            !entry.is_anti_item()
                && attributes & 0x400 == 0
                && (attributes >> 16) & 0o170000 != 0o120000,
            "The 7z archive contains a link or unsupported entry"
        );
        size = size.saturating_add(entry.size());
        ensure!(size <= MAX_ARCHIVE_SIZE, "The extracted 7z exceeds 4 GB");
    }
    archive
        .for_each_entries(|entry, input| {
            let relative = sevenz_path(entry.name())?;
            if !relative.components().any(|part| ignored(part.as_os_str())) {
                write_entry(
                    &destination.join(relative),
                    entry.is_directory(),
                    entry.size(),
                    input,
                )?;
            }
            Ok(true)
        })
        .context("Extracting the 7z archive")
}

fn sevenz_path(name: &str) -> io::Result<PathBuf> {
    let path = PathBuf::from(name.replace('\\', "/"));
    if name.is_empty()
        || name.contains(':')
        || !path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(io::Error::other(
            "The 7z path points outside the extraction folder",
        ));
    }
    Ok(path)
}

pub(super) fn unpack_zip(
    source: impl Read + Seek,
    destination: &Path,
    include: impl Fn(&Path) -> bool,
) -> Result<()> {
    let mut archive = zip::ZipArchive::new(source).context("Reading the ZIP archive")?;
    ensure!(
        archive.len() <= MAX_ENTRIES,
        "The ZIP archive contains too many files"
    );
    let mut size = 0u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let relative = entry
            .enclosed_name()
            .context("The ZIP path points outside the extraction folder")?;
        if entry.is_symlink() {
            bail!("The ZIP archive contains a symbolic link");
        }
        if relative.components().any(|part| ignored(part.as_os_str())) || !include(&relative) {
            continue;
        }
        size = size.saturating_add(entry.size());
        ensure!(size <= MAX_ARCHIVE_SIZE, "The extracted ZIP exceeds 4 GB");
        write_entry(
            &destination.join(relative),
            entry.is_dir(),
            entry.size(),
            entry,
        )?;
    }
    Ok(())
}

fn write_entry(path: &Path, directory: bool, size: u64, input: impl Read) -> io::Result<()> {
    if directory {
        return fs::create_dir_all(path);
    }
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("Invalid archive path"))?;
    fs::create_dir_all(parent)?;
    let mut output = OpenOptions::new().create_new(true).write(true).open(path)?;
    let copied = io::copy(&mut input.take(size + 1), &mut output)?;
    if copied != size {
        return Err(io::Error::other("Unexpected file size inside the archive"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_mod(root: &Path) -> PathBuf {
        let path = root.join("Hello");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("Entry.dll"), b"example").unwrap();
        fs::write(
            path.join("juniboot.json"),
            br#"{"id":"Juniboot.Hello","version":"1.0.0","entryDll":"Entry.dll","entryType":"Hello.Entry"}"#,
        ).unwrap();
        path
    }

    #[test]
    fn zipped_modpack_round_trips_and_reuses_existing_version() {
        let lab = tempfile::tempdir().unwrap();
        let root = lab.path();
        let mut catalog = Catalog::load(root).unwrap();
        let path = sample_mod(root);
        let (count, profile) = ImportSource::read(&path)
            .unwrap()
            .install(root, &mut catalog, true)
            .unwrap();
        assert_eq!(count, 1);
        let profile = profile.unwrap();
        let archive = root.join("example.zip");
        export(root, &catalog, &profile, &archive).unwrap();
        let (added, duplicate) = ImportSource::read(&archive)
            .unwrap()
            .install(root, &mut catalog, false)
            .unwrap();
        assert_eq!(added, 0);
        let duplicate = duplicate.unwrap();
        assert_ne!(duplicate.key, profile.key);
        assert_eq!(duplicate.enabled, profile.enabled);
        assert_eq!(duplicate.name, profile.name);
        assert_eq!(Catalog::load(root).unwrap().active, Some(duplicate.key));
    }

    #[test]
    fn imports_mod_manifests_with_trailing_commas_in_nested_fields() -> Result<()> {
        let lab = tempfile::tempdir()?;
        fs::write(
            lab.path().join("manifest.json"),
            br#"{
                "Name": "Swamp", "UniqueID": "Example.Swamp", "Version": "1.0",
                "ContentPackFor": { "UniqueID": "Example.Patcher", },
                "UpdateKeys": [ "Nexus:81", ],
            }"#,
        )?;
        let source = ImportSource::read(lab.path())?;
        assert_eq!(source.items[0].1.id, "Example.Swamp");
        assert_eq!(source.items[0].1.nexus.as_ref().unwrap().mod_id, 81);
        Ok(())
    }

    #[test]
    fn disabling_a_mod_preserves_its_per_profile_config() {
        let lab = tempfile::tempdir().unwrap();
        let root = lab.path();
        let mut catalog = Catalog::load(root).unwrap();
        let path = sample_mod(root);
        let (_, profile) = ImportSource::read(&path)
            .unwrap()
            .install(root, &mut catalog, true)
            .unwrap();
        let profile = profile.unwrap();
        let active = stage_profile(root, &catalog, &profile).unwrap();
        let config = active
            .join(profile.enabled[0].to_string())
            .join("config.json");
        fs::write(&config, "profile-specific").unwrap();
        let disabled = Profile {
            enabled: Vec::new(),
            ..profile.clone()
        };
        stage_profile(root, &catalog, &disabled).unwrap();
        assert!(!config.exists());
        stage_profile(root, &catalog, &profile).unwrap();
        assert_eq!(fs::read_to_string(config).unwrap(), "profile-specific");
        assert!(!path.join("config.json").exists());
    }

    #[test]
    fn nexus_update_switches_only_the_chosen_profile_and_carries_its_config() -> Result<()> {
        let root = tempfile::tempdir()?;
        let old_dir = root.path().join("old");
        let new_dir = root.path().join("new");
        for (dir, version) in [(&old_dir, "1.0.0"), (&new_dir, "1.10.0")] {
            fs::create_dir(dir)?;
            fs::write(
                dir.join("manifest.json"),
                format!(
                    r#"{{"UniqueID":"Farm.Test","Name":"Farm test","Version":"{version}","UpdateKeys":["Nexus:77"]}}"#
                ),
            )?;
        }
        let mut catalog = Catalog::default();
        let (_, chosen) = ImportSource::read(&old_dir)?.install(root.path(), &mut catalog, true)?;
        let mut chosen = chosen.unwrap();
        let old = chosen.enabled[0];
        catalog.mods[0].nexus = None;
        let expected =
            installed_nexus(root.path(), &catalog.mods[0]).context("Legacy update key missing")?;
        assert_eq!(expected.mod_id, 77);
        let mut pinned = chosen.clone();
        pinned.key = Uuid::new_v4();
        catalog.profiles.push(pinned.clone());
        let active = stage_profile(root.path(), &catalog, &chosen)?;
        fs::write(
            active.join(old.to_string()).join("config.json"),
            b"profile-specific",
        )?;
        ImportSource::read(&new_dir)?
            .with_nexus(NexusSource {
                mod_id: 77,
                file_id: Some(110),
                version: Some("1.10.0".into()),
                main: Some(true),
            })
            .install_with(root.path(), &mut catalog, false, |catalog, imported| {
                apply_nexus_update(
                    root.path(),
                    catalog,
                    imported,
                    old,
                    Some(chosen.key),
                    &expected,
                )
            })?;
        chosen = catalog.profile(chosen.key)?.clone();
        let updated = chosen.enabled[0];
        assert_ne!(updated, old);
        assert_eq!(catalog.profile(pinned.key)?.enabled, vec![old]);
        assert!(root.path().join("library").join(old.to_string()).is_dir());
        let active = stage_profile(root.path(), &catalog, &chosen)?;
        assert_eq!(
            fs::read(active.join(updated.to_string()).join("config.json"))?,
            b"profile-specific"
        );
        assert!(!active.join(old.to_string()).is_dir());
        Ok(())
    }

    #[test]
    fn stages_texture_only_mod_in_a_juniboot_profile() {
        let lab = tempfile::tempdir().unwrap();
        let root = lab.path();
        let mut catalog = Catalog::load(root).unwrap();
        let path = root.join("Portraits");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("portrait.png"), b"image placeholder").unwrap();
        fs::write(
            path.join("juniboot.json"),
            br#"{
            "id": "Visual.Portrait", "version": "1.0.0",
            "textures": [{"target": "Portraits/Abigail", "png": "portrait.png"}]
        }"#,
        )
        .unwrap();
        let (_, profile) = ImportSource::read(&path)
            .unwrap()
            .install(root, &mut catalog, true)
            .unwrap();
        let profile = profile.unwrap();
        assert_eq!(profile.runtime, Runtime::Juniboot);
        let mods =
            crate::mods::plan(&stage_profile(root, &catalog, &profile).unwrap(), false).unwrap();
        assert_eq!(mods.mods[0].textures[0].target, "Portraits/Abigail");
        assert!(mods.mods[0].assembly.is_none());
    }

    #[test]
    fn imports_smapi_manifests_with_comments_and_trailing_commas() -> Result<()> {
        let lab = tempfile::tempdir()?;
        let root = lab.path();
        let pack = root.join("example");
        fs::create_dir(&pack)?;
        fs::write(
            pack.join("manifest.json"),
            r#"{
                // This package is loaded by Content Patcher.
                "uniqueId": "Sample.ContentPack",
                "name": "Example pack",
                "version": "1.0.0",
                "Description": null,
                "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" },
            }"#,
        )?;
        let import = ImportSource::read(&pack)?;
        let mut catalog = Catalog::load(root)?;
        let (_, profile) = import.install(root, &mut catalog, true)?;
        assert_eq!(profile.context("missing profile")?.runtime, Runtime::Smapi);
        assert_eq!(catalog.mods[0].id, "Sample.ContentPack");
        Ok(())
    }

    #[test]
    fn rejects_archive_paths_outside_extraction_directory() {
        use std::io::Write;

        let lab = tempfile::tempdir().unwrap();
        let archive = lab.path().join("malformed.zip");
        let destination = lab.path().join("extracted");
        fs::create_dir(&destination).unwrap();
        let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
        writer
            .start_file("../escaped.txt", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"unexpected data").unwrap();
        writer.finish().unwrap();
        assert!(extract_zip(&archive, &destination).is_err());
        assert!(!lab.path().join("escaped.txt").exists());
    }
}
