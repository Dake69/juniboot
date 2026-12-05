use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::{Deserialize, Serialize};

use super::{Dependency, Manifest, Mod, package_file, valid_id, validate_dependencies};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OriginalManifest {
    #[serde(rename = "UniqueID", alias = "UniqueId", alias = "uniqueId")]
    id: String,
    #[serde(alias = "name")]
    name: String,
    #[serde(alias = "version")]
    version: String,
    #[serde(alias = "entryDll")]
    entry_dll: Option<PathBuf>,
    #[serde(alias = "contentPackFor")]
    content_pack_for: Option<OriginalDependency>,
    #[serde(default, alias = "dependencies")]
    dependencies: Vec<OriginalDependency>,
    #[serde(default, alias = "author")]
    author: Option<String>,
    #[serde(default, alias = "description")]
    description: Option<String>,
    #[serde(alias = "minimumApiVersion")]
    minimum_api_version: Option<String>,
    #[serde(alias = "minimumGameVersion")]
    minimum_game_version: Option<String>,
    #[serde(default, alias = "updateKeys")]
    update_keys: Option<Vec<String>>,
    #[serde(flatten)]
    extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OriginalDependency {
    #[serde(rename = "UniqueID", alias = "UniqueId", alias = "uniqueId")]
    id: String,
    #[serde(alias = "minimumVersion")]
    minimum_version: Option<String>,
    #[serde(alias = "isRequired")]
    is_required: Option<bool>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApiManifest {
    author: String,
    description: String,
    entry_dll: Option<PathBuf>,
    minimum_api_version: Option<Version>,
    minimum_game_version: Option<String>,
    update_keys: Vec<String>,
    content_pack_for: Option<ApiDependency>,
    dependencies: Vec<ApiDependency>,
    extra_fields: BTreeMap<String, serde_json::Value>,
}

impl ApiManifest {
    pub(super) fn optional_dependencies(&self) -> impl Iterator<Item = (&str, Option<&Version>)> {
        self.dependencies
            .iter()
            .filter(|dependency| !dependency.is_required)
            .map(|dependency| {
                (
                    dependency.unique_id.as_str(),
                    dependency.minimum_version.as_ref(),
                )
            })
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiDependency {
    unique_id: String,
    minimum_version: Option<Version>,
    is_required: bool,
}

impl TryFrom<OriginalDependency> for ApiDependency {
    type Error = anyhow::Error;

    fn try_from(dependency: OriginalDependency) -> Result<Self> {
        Ok(Self {
            unique_id: dependency.id,
            minimum_version: dependency
                .minimum_version
                .as_deref()
                .map(parse_version)
                .transpose()?,
            is_required: dependency.is_required.unwrap_or(true),
        })
    }
}

pub(super) fn read_mod(directory: &Path, path: &Path) -> Result<Mod> {
    const LIMIT: u64 = 1024 * 1024;
    let mut bytes = Vec::new();
    File::open(path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= LIMIT, "manifest exceeds 1 MiB");
    let original: OriginalManifest =
        serde_json_lenient::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))?;
    ensure!(valid_id(&original.id), "invalid mod ID {:?}", original.id);
    let assembly = match (&original.entry_dll, &original.content_pack_for) {
        (Some(entry), None) => Some(package_file(directory, entry, "EntryDll", "dll")?),
        (None, Some(_)) => None,
        _ => anyhow::bail!("declare either EntryDll or ContentPackFor"),
    };
    let api_manifest = ApiManifest {
        author: original.author.unwrap_or_default(),
        description: original.description.unwrap_or_default(),
        entry_dll: original.entry_dll.clone(),
        minimum_api_version: original
            .minimum_api_version
            .as_deref()
            .map(parse_version)
            .transpose()?,
        minimum_game_version: original.minimum_game_version,
        update_keys: original.update_keys.unwrap_or_default(),
        content_pack_for: original
            .content_pack_for
            .map(ApiDependency::try_from)
            .transpose()?,
        dependencies: original
            .dependencies
            .into_iter()
            .map(ApiDependency::try_from)
            .collect::<Result<_>>()?,
        extra_fields: original.extra_fields,
    };
    let mut dependencies = api_manifest
        .dependencies
        .iter()
        .filter(|dependency| dependency.is_required)
        .map(|dependency| Dependency {
            id: dependency.unique_id.clone(),
            min_version: dependency.minimum_version.clone(),
        })
        .collect::<Vec<_>>();
    let content_pack_for = if let Some(owner) = &api_manifest.content_pack_for {
        let minimum = owner.minimum_version.clone();
        if let Some(existing) = dependencies
            .iter_mut()
            .find(|dep| dep.id.eq_ignore_ascii_case(&owner.unique_id))
        {
            if let Some(version) = minimum
                && existing
                    .min_version
                    .as_ref()
                    .is_none_or(|current| version.cmp_precedence(current).is_gt())
            {
                existing.min_version = Some(version);
            }
        } else {
            dependencies.push(Dependency {
                id: owner.unique_id.clone(),
                min_version: minimum,
            });
        }
        Some(owner.unique_id.clone())
    } else {
        None
    };
    validate_dependencies(&dependencies)?;
    Ok(Mod {
        manifest: Manifest {
            id: original.id,
            name: original.name,
            version: parse_version(&original.version)?,
            entry_dll: original.entry_dll,
            entry_type: None,
            native: None,
            content_pack_for: None,
            _update_keys: Vec::new(),
            textures: Vec::new(),
            load_from_disk: true,
            dependencies,
            description: String::new(),
            author: String::new(),
        },
        assembly,
        native: None,
        textures: Vec::new(),
        manifest_path: path.to_owned(),
        compatibility: true,
        content_pack_for,
        api_manifest: Some(api_manifest),
    })
}

pub(crate) fn parse_version(value: &str) -> Result<Version> {
    if let Ok(version) = Version::parse(value) {
        return Ok(version);
    }
    let split = value.find(['-', '+']).unwrap_or(value.len());
    let (release, suffix) = value.split_at(split);
    let dots = release.bytes().filter(|byte| *byte == b'.').count();
    let padded = format!(
        "{release}{}{suffix}",
        ".0".repeat(2usize.saturating_sub(dots))
    );
    Version::parse(&padded).with_context(|| format!("invalid mod version {value:?}"))
}
