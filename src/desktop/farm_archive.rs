use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{farm_profile::Summary, farm_scene};

const FILE: &str = "farm-profile.json";
const MAX_BYTES: usize = 10 * 1024 * 1024;

pub(super) struct Archive(PathBuf);

pub(super) struct Pending {
    pub revision: String,
    pub document: Vec<u8>,
}

#[derive(Clone)]
pub(super) struct Snapshot {
    farm: String,
    revision: String,
}

#[derive(Deserialize, Serialize)]
struct Consent {
    farm: String,
    revision: Option<String>,
}

pub(super) fn farm_id(summary: &Summary) -> String {
    format!(
        "{:x}",
        Sha256::digest(summary.save_folder.as_os_str().as_encoded_bytes())
    )
}

impl Archive {
    pub(super) fn new(root: &Path) -> Self {
        Self(root.to_owned())
    }

    pub(super) fn capture(&self, summary: &Summary) -> Result<Snapshot> {
        self.save(
            farm_id(summary),
            &serde_json::to_vec(&farm_scene::Export {
                summary,
                scene: farm_scene::read(&self.0, summary).unwrap_or_default(),
                perfection: summary.perfection.as_deref().cloned(),
            })?,
        )
    }

    fn save(&self, farm: String, document: &[u8]) -> Result<Snapshot> {
        ensure!(
            document.len() <= MAX_BYTES,
            "The farm profile exceeds the size limit"
        );
        if read(&self.0.join(FILE), MAX_BYTES)
            .ok()
            .flatten()
            .as_deref()
            != Some(document)
        {
            self.write(FILE, document)?;
        }
        Ok(Snapshot {
            farm,
            revision: format!("{:x}", Sha256::digest(document)),
        })
    }

    fn consent_file(scope: &str) -> String {
        format!("farm-sync-{scope}.json")
    }

    fn consent(&self, scope: &str) -> Result<Option<Consent>> {
        Ok(read(&self.0.join(Self::consent_file(scope)), 512)?
            .and_then(|bytes| serde_json::from_slice(&bytes).ok()))
    }

    pub(super) fn enabled(&self, scope: &str, farm: &str) -> Result<bool> {
        Ok(self
            .consent(scope)?
            .is_some_and(|consent| consent.farm == farm))
    }

    pub(super) fn set_enabled(&self, scope: &str, farm: &str, enabled: bool) -> Result<()> {
        let file = Self::consent_file(scope);
        if enabled {
            if !self.enabled(scope, farm)? {
                self.write(
                    &file,
                    &serde_json::to_vec(&Consent {
                        farm: farm.to_owned(),
                        revision: None,
                    })?,
                )?;
            }
        } else if self.enabled(scope, farm)? {
            match fs::remove_file(self.0.join(file)) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    pub(super) fn pending(&self, scope: &str, snapshot: &Snapshot) -> Result<Option<Pending>> {
        let Some(consent) = self.consent(scope)? else {
            return Ok(None);
        };
        if consent.farm != snapshot.farm || consent.revision.as_ref() == Some(&snapshot.revision) {
            return Ok(None);
        }
        let Some(document) = read(&self.0.join(FILE), MAX_BYTES)? else {
            return Ok(None);
        };
        let revision = format!("{:x}", Sha256::digest(&document));
        if revision != snapshot.revision {
            return Ok(None);
        }
        Ok(Some(Pending { revision, document }))
    }

    pub(super) fn acknowledge(
        &self,
        scope: &str,
        snapshot: &Snapshot,
        revision: String,
    ) -> Result<()> {
        if revision == snapshot.revision
            && let Some(mut consent) = self.consent(scope)?
            && consent.farm == snapshot.farm
        {
            consent.revision = Some(revision);
            self.write(&Self::consent_file(scope), &serde_json::to_vec(&consent)?)?;
        }
        Ok(())
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(&self.0)?;
        file.write_all(bytes)?;
        file.as_file().sync_all()?;
        file.persist(self.0.join(name))?;
        Ok(())
    }
}

fn read(path: &Path, max: usize) -> Result<Option<Vec<u8>>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(max as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= max,
        "The farm profile exceeds the size limit"
    );
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uploads_only_the_approved_farm_for_the_same_account() {
        let root = tempfile::tempdir().unwrap();
        let archive = Archive::new(root.path());
        let first = archive
            .save("meadow".into(), br#"{"version":1,"farm":"first"}"#)
            .unwrap();
        assert!(archive.pending("alice", &first).unwrap().is_none());
        archive.set_enabled("alice", "meadow", true).unwrap();
        let upload = archive.pending("alice", &first).unwrap().unwrap();
        assert!(archive.pending("bob", &first).unwrap().is_none());
        archive
            .acknowledge("alice", &first, upload.revision.clone())
            .unwrap();
        assert!(archive.pending("alice", &first).unwrap().is_none());

        let second_document = br#"{"version":1,"farm":"second"}"#;
        let second = archive.save("meadow".into(), second_document).unwrap();
        archive
            .acknowledge("alice", &second, upload.revision)
            .unwrap();

        let reopened = Archive::new(root.path());
        assert_eq!(
            reopened
                .pending("alice", &second)
                .unwrap()
                .unwrap()
                .document,
            second_document
        );
        let other_farm = reopened.save("river".into(), second_document).unwrap();
        assert!(reopened.pending("alice", &other_farm).unwrap().is_none());
        reopened.set_enabled("alice", "meadow", false).unwrap();
        reopened
            .acknowledge("alice", &second, second.revision.clone())
            .unwrap();
        assert!(!reopened.enabled("alice", "meadow").unwrap());
    }
}
