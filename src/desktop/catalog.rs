use std::collections::BTreeSet;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const STARTER_NAME: &str = "My Farm";
const STARTER_DESCRIPTION: &str = "A personal modpack for Stardew Valley.";
// Exact strings persisted by earlier releases for the default profile.
const LEGACY_STARTER_NAME: &str = "\u{41c}\u{43e}\u{44f} \u{444}\u{435}\u{440}\u{43c}\u{430}";
const LEGACY_STARTER_DESCRIPTION: &str = "\u{41b}\u{438}\u{447}\u{43d}\u{44b}\u{439} \u{43d}\u{430}\u{431}\u{43e}\u{440} \u{43c}\u{43e}\u{434}\u{43e}\u{432} \u{434}\u{43b}\u{44f} Stardew Valley.";

#[derive(Clone, Copy, Default, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    #[default]
    Juniboot,
    Smapi,
    Compatible,
}

impl Runtime {
    pub fn accepts(self, package: Self) -> bool {
        self == package || self == Self::Compatible
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub key: Uuid,
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub runtime: Runtime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nexus: Option<NexusSource>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NexusSource {
    pub mod_id: u32,
    pub file_id: Option<u32>,
    pub version: Option<String>,
    #[serde(default)]
    pub main: Option<bool>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub key: Uuid,
    pub name: String,
    pub description: String,
    pub runtime: Runtime,
    pub enabled: Vec<Uuid>,
    pub isolated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditProfile {
    pub key: Option<Uuid>,
    pub name: String,
    pub description: String,
    pub runtime: Runtime,
    pub enabled: Vec<Uuid>,
    pub isolated: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub game_dir: Option<PathBuf>,
    pub active: Option<Uuid>,
    pub mods: Vec<InstalledMod>,
    pub profiles: Vec<Profile>,
}

impl Default for Catalog {
    fn default() -> Self {
        let key = Uuid::new_v4();
        Self {
            game_dir: None,
            active: Some(key),
            mods: Vec::new(),
            profiles: vec![Profile {
                key,
                name: STARTER_NAME.to_owned(),
                description: STARTER_DESCRIPTION.to_owned(),
                runtime: Runtime::Juniboot,
                enabled: Vec::new(),
                isolated: false,
            }],
        }
    }
}

impl Catalog {
    pub fn load(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        match fs::read(root.join("catalog.json")) {
            Ok(data) => {
                let mut catalog: Self =
                    serde_json::from_slice(&data).context("Reading the Juniboot catalog")?;
                let mut changed = false;
                for profile in &mut catalog.profiles {
                    if profile.name == LEGACY_STARTER_NAME
                        && profile.description == LEGACY_STARTER_DESCRIPTION
                    {
                        profile.name = STARTER_NAME.to_owned();
                        profile.description = STARTER_DESCRIPTION.to_owned();
                        changed = true;
                    }
                }
                if changed {
                    catalog.write(root)?;
                }
                Ok(catalog)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let catalog = Self::default();
                catalog.write(root)?;
                Ok(catalog)
            }
            Err(error) => Err(error.into()),
        }
    }

    pub fn write(&self, root: &Path) -> Result<()> {
        let mut temp = tempfile::NamedTempFile::new_in(root)?;
        {
            let mut writer = BufWriter::new(temp.as_file_mut());
            serde_json::to_writer_pretty(&mut writer, self)?;
            writer.flush()?;
        }
        temp.as_file().sync_all()?;
        temp.persist(root.join("catalog.json"))?;
        Ok(())
    }

    pub fn profile(&self, key: Uuid) -> Result<&Profile> {
        self.profiles
            .iter()
            .find(|profile| profile.key == key)
            .context("Modpack not found")
    }

    pub fn selected_mods(&self, profile: &Profile) -> Result<Vec<&InstalledMod>> {
        let mut ids = BTreeSet::new();
        let mut result = Vec::new();
        for key in &profile.enabled {
            let item = self
                .mods
                .iter()
                .find(|item| item.key == *key)
                .context("Mod is missing from the library")?;
            ensure!(
                profile.runtime.accepts(item.runtime),
                "{} requires a different loader",
                item.name
            );
            ensure!(
                ids.insert(item.id.to_lowercase()),
                "Select one version of {}",
                item.name
            );
            result.push(item);
        }
        Ok(result)
    }

    pub fn save_profile(&mut self, input: EditProfile) -> Result<Profile> {
        let name = input.name.trim();
        ensure!(
            !name.is_empty() && name.chars().count() <= 70,
            "Enter a name between 1 and 70 characters"
        );
        ensure!(
            input.description.chars().count() <= 240,
            "Keep the description within 240 characters"
        );
        let profile = Profile {
            key: input.key.unwrap_or_else(Uuid::new_v4),
            name: name.to_owned(),
            description: input.description.trim().to_owned(),
            runtime: input.runtime,
            enabled: input.enabled,
            isolated: input.isolated && super::supports_isolation(),
        };
        self.selected_mods(&profile)?;
        if let Some(key) = input.key {
            let saved = self
                .profiles
                .iter_mut()
                .find(|profile| profile.key == key)
                .context("Modpack not found")?;
            *saved = profile.clone();
        } else {
            self.profiles.push(profile.clone());
        }
        Ok(profile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_only_the_old_starter_labels_and_keeps_profile_identity() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let mut catalog = Catalog::default();
        let legacy = &mut catalog.profiles[0];
        legacy.name = LEGACY_STARTER_NAME.into();
        legacy.description = LEGACY_STARTER_DESCRIPTION.into();
        legacy.isolated = true;
        let key = legacy.key;
        catalog.profiles.push(Profile {
            key: Uuid::new_v4(),
            name: LEGACY_STARTER_NAME.into(),
            description: "Custom description".into(),
            runtime: Runtime::Juniboot,
            enabled: Vec::new(),
            isolated: false,
        });
        catalog.write(root).unwrap();

        let translated = Catalog::load(root).unwrap();
        assert_eq!(translated.active, Some(key));
        assert_eq!(translated.profiles[0].key, key);
        assert_eq!(translated.profiles[0].name, STARTER_NAME);
        assert_eq!(translated.profiles[0].description, STARTER_DESCRIPTION);
        assert!(translated.profiles[0].isolated);
        assert_eq!(translated.profiles[1].name, LEGACY_STARTER_NAME);
        let persisted: Catalog =
            serde_json::from_slice(&fs::read(root.join("catalog.json")).unwrap()).unwrap();
        assert_eq!(persisted.profiles[0].name, STARTER_NAME);
    }
}
