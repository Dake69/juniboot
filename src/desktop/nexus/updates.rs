use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;
use semver::Version;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{API, Files, GAME, ModFile, Nexus};
use crate::desktop::{
    catalog::{Catalog, NexusSource},
    packages,
};

fn version(value: &str) -> Option<Version> {
    let value = value.trim().trim_start_matches(['v', 'V']);
    crate::mods::compatibility::parse_version(value).ok()
}

pub(in crate::desktop) fn compare_versions(left: &str, right: &str) -> Option<Ordering> {
    Some(version(left)?.cmp_precedence(&version(right)?))
}

fn stable(file: &ModFile) -> bool {
    version(&file.version).is_some_and(|version| version.pre.is_empty())
}

fn latest<'a>(files: impl Iterator<Item = &'a ModFile>) -> Option<&'a ModFile> {
    files.max_by(|a, b| {
        stable(a)
            .cmp(&stable(b))
            .then_with(|| match (version(&a.version), version(&b.version)) {
                (Some(a), Some(b)) => a.cmp_precedence(&b),
                (a, b) => a.is_some().cmp(&b.is_some()),
            })
            .then_with(|| a.is_primary.cmp(&b.is_primary))
            .then_with(|| a.uploaded_timestamp.cmp(&b.uploaded_timestamp))
            .then_with(|| a.file_id.cmp(&b.file_id))
    })
}

impl ModFile {
    fn main(&self) -> bool {
        self.category_name.as_deref() == Some("MAIN")
    }

    fn current(&self) -> bool {
        matches!(
            self.category_name.as_deref(),
            Some("MAIN" | "OPTIONAL" | "MISCELLANEOUS")
        )
    }
}

impl Files {
    pub(super) fn latest_main(&self) -> Option<&ModFile> {
        latest(self.files.iter().filter(|file| file.main())).or_else(|| {
            latest(
                self.files
                    .iter()
                    .filter(|file| file.current() && file.is_primary),
            )
        })
    }

    fn update_for(&self, source: &NexusSource, manifest_version: &str) -> Option<&ModFile> {
        let installed = source
            .file_id
            .and_then(|id| self.files.iter().find(|file| file.file_id == id));
        let installed_version = source
            .version
            .as_deref()
            .or(installed.map(|file| file.version.as_str()))
            .unwrap_or(manifest_version);
        let eligible = |file: &&ModFile| {
            file.current()
                && stable(file)
                && compare_versions(&file.version, installed_version) == Some(Ordering::Greater)
        };

        let ancestor = source.file_id.or_else(|| {
            let mut matching = self
                .files
                .iter()
                .filter(|file| {
                    file.current() || file.category_name.as_deref() == Some("OLD_VERSION")
                })
                .filter(|file| {
                    compare_versions(&file.version, installed_version) == Some(Ordering::Equal)
                });
            let first = matching.next()?;
            matching.next().is_none().then_some(first.file_id)
        });
        if let Some(ancestor) = ancestor {
            let mut connected = BTreeSet::from([ancestor]);
            let mut pending = vec![ancestor];
            while let Some(file_id) = pending.pop() {
                for update in self
                    .file_updates
                    .iter()
                    .filter(|update| update.old_file_id == file_id)
                {
                    if connected.insert(update.new_file_id) {
                        pending.push(update.new_file_id);
                    }
                }
            }
            if let Some(file) = latest(
                self.files
                    .iter()
                    .filter(|file| connected.contains(&file.file_id))
                    .filter(eligible),
            ) {
                return Some(file);
            }
        }

        if let Some(installed) = installed {
            if matches!(
                installed.category_name.as_deref(),
                Some("OPTIONAL" | "MISCELLANEOUS")
            ) {
                return latest(
                    self.files
                        .iter()
                        .filter(|file| {
                            file.category_name == installed.category_name
                                && file.name.eq_ignore_ascii_case(&installed.name)
                        })
                        .filter(eligible),
                );
            }
            if !installed.name.is_empty()
                && let Some(file) = latest(
                    self.files
                        .iter()
                        .filter(|file| {
                            file.main() && file.name.eq_ignore_ascii_case(&installed.name)
                        })
                        .filter(eligible),
                )
            {
                return Some(file);
            }
        }

        if source.file_id.is_some()
            && source.main != Some(true)
            && !installed.is_some_and(ModFile::main)
        {
            return None;
        }
        let mut main = self.files.iter().filter(|file| file.main() && stable(file));
        let only = main.next()?;
        (main.next().is_none() && eligible(&only)).then_some(only)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::desktop) struct UpdateReport {
    items: Vec<Update>,
    checked: usize,
    failed: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::desktop) struct Update {
    key: Uuid,
    mod_id: u32,
    file_id: Option<u32>,
    version: String,
}

#[derive(Deserialize)]
struct PublicMod {
    data: PublicRelease,
}

#[derive(Deserialize)]
struct PublicRelease {
    version: Option<String>,
}

enum Remote {
    Files(Files),
    Published(Option<String>),
}

impl Nexus {
    pub(in crate::desktop) fn update_file(
        &self,
        source: &NexusSource,
        installed_version: &str,
    ) -> Result<Option<u32>> {
        Ok(self
            .releases(source.mod_id)?
            .update_for(source, installed_version)
            .map(|file| file.file_id))
    }
}

pub(in crate::desktop) fn check_updates(
    root: &Path,
    catalog: &Catalog,
    client: Option<&Nexus>,
) -> Result<UpdateReport> {
    let mut groups = BTreeMap::<u32, Vec<_>>::new();
    let enabled: BTreeSet<_> = catalog
        .profiles
        .iter()
        .flat_map(|profile| profile.enabled.iter().copied())
        .collect();
    for item in &catalog.mods {
        let archived = !enabled.contains(&item.key)
            && catalog.mods.iter().any(|other| {
                other.runtime == item.runtime
                    && other.id.eq_ignore_ascii_case(&item.id)
                    && compare_versions(&other.version, &item.version) == Some(Ordering::Greater)
            });
        if archived {
            continue;
        }
        if let Some(source) = packages::installed_nexus(root, item) {
            groups
                .entry(source.mod_id)
                .or_default()
                .push((item, source));
        }
    }
    let mut result = UpdateReport {
        items: Vec::new(),
        checked: 0,
        failed: 0,
    };
    if groups.is_empty() {
        return Ok(result);
    }
    let public = Nexus::new(None)?;
    for (id, items) in groups {
        let remote = client
            .and_then(|private| private.releases(id).ok())
            .map(Remote::Files)
            .map_or_else(
                || {
                    public
                        .read::<PublicMod>(
                            public.api.get(format!("{API}/v3/games/{GAME}/mods/{id}")),
                        )
                        .map(|release| Remote::Published(release.data.version))
                },
                Ok,
            );
        let Ok(remote) = remote else {
            result.failed += items.len();
            continue;
        };
        for (item, source) in items {
            result.checked += 1;
            let candidate = match &remote {
                Remote::Files(releases) => releases
                    .update_for(&source, &item.version)
                    .map(|file| (file.version.clone(), Some(file.file_id))),
                Remote::Published(latest) => latest.as_deref().and_then(|latest| {
                    let parsed = version(latest)?;
                    let current = source.version.as_deref().unwrap_or(&item.version);
                    (parsed.pre.is_empty()
                        && compare_versions(latest, current) == Some(Ordering::Greater))
                    .then(|| (latest.to_owned(), None))
                }),
            };
            if let Some((version, file_id)) = candidate {
                result.items.push(Update {
                    key: item.key,
                    mod_id: id,
                    file_id,
                    version,
                });
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommends_newest_stable_main_file_and_follows_the_installed_variant() -> Result<()> {
        let files: Files = serde_json::from_str(
            r#"{
            "files": [
                {"file_id": 1, "name": "Base", "version": "1.9", "category_name": "MAIN", "is_primary": true},
                {"file_id": 2, "name": "Base", "version": "1.10.0", "category_name": "MAIN"},
                {"file_id": 3, "name": "Base", "version": "2.0.0-beta.1", "category_name": "MAIN"},
                {"file_id": 4, "name": "Extra", "version": "4.0.0", "category_name": "OPTIONAL"},
                {"file_id": 5, "name": "Extra renamed", "version": "4.1.0", "category_name": "OPTIONAL"},
                {"file_id": 6, "name": "Removed", "version": "9.0.0", "category_name": "DELETED"}
            ],
            "file_updates": [{"old_file_id": 4, "new_file_id": 5}]
        }"#,
        )?;
        assert_eq!(files.latest_main().map(|file| file.file_id), Some(2));
        let source = NexusSource {
            mod_id: 1,
            file_id: Some(4),
            version: None,
            main: Some(false),
        };
        assert_eq!(
            files.update_for(&source, "0.1.0").map(|file| file.file_id),
            Some(5)
        );
        let source = NexusSource {
            file_id: Some(2),
            main: Some(true),
            ..source
        };
        assert!(files.update_for(&source, "0.1.0").is_none());
        Ok(())
    }

    #[test]
    #[ignore = "uses the public Nexus Mods API"]
    fn detects_an_old_expanded_version_without_nexus_credentials() -> Result<()> {
        use crate::desktop::catalog::{InstalledMod, Runtime};
        let root = tempfile::tempdir()?;
        let mut catalog = Catalog::default();
        catalog.mods.push(InstalledMod {
            key: Uuid::new_v4(),
            id: "Example.Expanded".into(),
            name: "Stardew Valley Expanded".into(),
            description: String::new(),
            author: String::new(),
            runtime: Runtime::Smapi,
            version: "1.0.0".into(),
            nexus: Some(NexusSource {
                mod_id: 3753,
                file_id: None,
                version: None,
                main: None,
            }),
        });
        let result = check_updates(root.path(), &catalog, None)?;
        assert_eq!((result.checked, result.failed), (1, 0));
        assert_eq!(result.items.len(), 1);
        assert_eq!(result.items[0].mod_id, 3753);
        assert!(result.items[0].file_id.is_none());
        Ok(())
    }
}
