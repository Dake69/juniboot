pub(crate) mod compatibility;
mod diagnostic;
mod resolve;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::{Deserialize, Serialize};

use diagnostic::Diagnostic;

pub(crate) const MANIFEST: &str = "juniboot.json";
const MAX_MANIFEST_SIZE: u64 = 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    id: String,
    version: Version,
    entry_dll: Option<PathBuf>,
    entry_type: Option<String>,
    native: Option<NativePackage>,
    content_pack_for: Option<String>,
    #[serde(default, rename = "updateKeys")]
    _update_keys: Vec<String>,
    #[serde(default)]
    textures: Vec<TextureDeclaration>,
    #[serde(default)]
    load_from_disk: bool,
    #[serde(default)]
    name: String,
    #[serde(default)]
    #[cfg_attr(not(feature = "desktop"), allow(dead_code))]
    description: String,
    #[serde(default)]
    #[cfg_attr(not(feature = "desktop"), allow(dead_code))]
    author: String,
    #[serde(default)]
    dependencies: Vec<Dependency>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Dependency {
    id: String,
    min_version: Option<Version>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NativePackage {
    pub(crate) abi: u32,
    pub(crate) libraries: BTreeMap<String, PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TextureDeclaration {
    target: String,
    png: PathBuf,
}

#[derive(Clone, Serialize)]
pub(crate) struct TextureReplacement {
    pub target: String,
    pub png: PathBuf,
}

struct Mod {
    manifest: Manifest,
    assembly: Option<PathBuf>,
    native: Option<NativePackage>,
    textures: Vec<TextureReplacement>,
    manifest_path: PathBuf,
    compatibility: bool,
    content_pack_for: Option<String>,
    api_manifest: Option<compatibility::ApiManifest>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedMod {
    pub id: String,
    pub name: String,
    pub version: Version,
    pub assembly: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) native: Option<NativePackage>,
    pub entry_type: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub compatibility: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_pack_for: Option<String>,
    #[serde(skip)]
    pub(crate) api_manifest: Option<compatibility::ApiManifest>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub textures: Vec<TextureReplacement>,
    pub requires: Vec<String>,
    #[serde(skip)]
    pub(crate) root: PathBuf,
    #[serde(skip)]
    pub(crate) load_from_disk: bool,
}

#[derive(Default, Serialize)]
pub struct Plan {
    pub mods: Vec<PlannedMod>,
    diagnostics: Vec<Diagnostic>,
    #[serde(rename = "discoveryMs", serialize_with = "serialize_millis")]
    discovery_time: Duration,
    #[serde(rename = "resolutionMs", serialize_with = "serialize_millis")]
    resolution_time: Duration,
}

fn serialize_millis<S: serde::Serializer>(
    duration: &Duration,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    serializer.serialize_f64(duration.as_secs_f64() * 1000.0)
}

impl Plan {
    pub(crate) fn require_complete(&self) -> Result<()> {
        ensure!(
            self.diagnostics.is_empty(),
            "fix the {} package diagnostics before building the game",
            self.diagnostics.len()
        );
        Ok(())
    }
}

pub fn print_json(plan: &Plan) -> Result<()> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct ScanReport<'a> {
        schema_version: u32,
        #[serde(flatten)]
        plan: &'a Plan,
    }

    use std::io::Write;
    let mut output = std::io::stdout().lock();
    serde_json::to_writer_pretty(
        &mut output,
        &ScanReport {
            schema_version: 1,
            plan,
        },
    )?;
    writeln!(output)?;
    Ok(())
}

pub fn plan(root: &Path, compatibility: bool) -> Result<Plan> {
    let mut plan = Plan::default();
    let start = Instant::now();
    let root = root
        .canonicalize()
        .with_context(|| format!("opening mods directory {}", root.display()))?;
    ensure!(root.is_dir(), "{} is not a directory", root.display());
    let mods = discover(&root, &mut plan.diagnostics, compatibility)?;
    plan.discovery_time = start.elapsed();

    let start = Instant::now();
    resolve::resolve(mods, &mut plan);
    plan.resolution_time = start.elapsed();
    Ok(plan)
}

fn discover(
    root: &Path,
    diagnostics: &mut Vec<Diagnostic>,
    compatibility: bool,
) -> Result<BTreeMap<String, Mod>> {
    let mut mods: BTreeMap<String, Mod> = BTreeMap::new();
    let mut duplicates = BTreeSet::new();
    let mut directories = vec![root.to_path_buf()];
    while let Some(directory) = directories.pop() {
        let legacy = directory.join("manifest.json");
        let native = directory.join(MANIFEST);
        let use_legacy = compatibility
            && matches!(fs::symlink_metadata(&native), Err(error) if error.kind() == std::io::ErrorKind::NotFound)
            && legacy.is_file();
        let manifest_path = if use_legacy { legacy } else { native };
        match fs::symlink_metadata(&manifest_path) {
            Ok(metadata) if !metadata.is_file() => {
                diagnostics.push(Diagnostic::InvalidManifest {
                    path: manifest_path,
                    detail: "expected a regular file".to_owned(),
                });
            }
            Ok(_) => match if use_legacy {
                compatibility::read_mod(&directory, &manifest_path)
            } else {
                read_mod(&directory, &manifest_path)
            } {
                Ok(package) => {
                    let id = package.manifest.id.to_ascii_lowercase();
                    if let Some(previous) = mods.remove(&id) {
                        diagnostics.push(Diagnostic::DuplicateId {
                            id: id.clone(),
                            path: package.assembly.unwrap_or(package.manifest_path),
                            previous: Some(previous.assembly.unwrap_or(previous.manifest_path)),
                        });
                        duplicates.insert(id);
                    } else if duplicates.contains(&id) {
                        diagnostics.push(Diagnostic::DuplicateId {
                            id,
                            path: package.assembly.unwrap_or(package.manifest_path),
                            previous: None,
                        });
                    } else {
                        mods.insert(id, package);
                    }
                }
                Err(error) => diagnostics.push(Diagnostic::InvalidManifest {
                    path: manifest_path,
                    detail: format!("{error:#}"),
                }),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if directory.join("manifest.json").is_file() {
                    diagnostics.push(Diagnostic::SmapiPackage { path: directory });
                    continue;
                }
                let children = fs::read_dir(&directory);
                let children = match children {
                    Ok(children) => children,
                    Err(error) if directory != root => {
                        diagnostics.push(Diagnostic::UnreadablePath {
                            path: directory.clone(),
                            detail: error.to_string(),
                        });
                        continue;
                    }
                    Err(error) => {
                        return Err(error).with_context(|| format!("scanning {}", root.display()));
                    }
                };
                let mut subdirectories = Vec::new();
                for child in children {
                    let child = match child {
                        Ok(child) => child,
                        Err(error) => {
                            diagnostics.push(Diagnostic::UnreadablePath {
                                path: directory.clone(),
                                detail: error.to_string(),
                            });
                            continue;
                        }
                    };
                    if child.file_name().to_string_lossy().starts_with('.') {
                        continue;
                    }
                    match child.file_type() {
                        Ok(kind) if kind.is_dir() => subdirectories.push(child.path()),
                        Ok(_) => {}
                        Err(error) => {
                            diagnostics.push(Diagnostic::UnreadablePath {
                                path: child.path(),
                                detail: error.to_string(),
                            });
                        }
                    }
                }
                subdirectories.sort_unstable();
                directories.extend(subdirectories.into_iter().rev());
            }
            Err(error) => diagnostics.push(Diagnostic::UnreadablePath {
                path: manifest_path,
                detail: error.to_string(),
            }),
        }
    }
    Ok(mods)
}

pub(crate) fn manifest_bytes(path: &Path) -> Result<Vec<u8>> {
    ensure!(
        path.symlink_metadata()?.is_file(),
        "expected a regular manifest file"
    );
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_MANIFEST_SIZE + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_MANIFEST_SIZE,
        "manifest exceeds 1 MiB"
    );
    if bytes.starts_with(b"\xef\xbb\xbf") {
        bytes.drain(..3);
    }
    Ok(bytes)
}

fn read_mod(directory: &Path, path: &Path) -> Result<Mod> {
    let mut manifest: Manifest = serde_json::from_slice(&manifest_bytes(path)?)?;
    ensure!(valid_id(&manifest.id), "invalid mod ID {:?}", manifest.id);
    if let Some(owner) = &manifest.content_pack_for {
        ensure!(
            valid_id(owner) && !owner.eq_ignore_ascii_case(&manifest.id),
            "invalid content pack owner"
        );
        ensure!(
            manifest.native.is_none()
                && manifest.entry_dll.is_none()
                && manifest.entry_type.is_none()
                && manifest.textures.is_empty(),
            "a content pack contains data files and has no code or standalone texture replacements",
        );
        if !manifest
            .dependencies
            .iter()
            .any(|entry| entry.id.eq_ignore_ascii_case(owner))
        {
            manifest.dependencies.push(Dependency {
                id: owner.clone(),
                min_version: None,
            });
        }
    }
    let assembly = match (&manifest.entry_dll, &manifest.entry_type, &manifest.native) {
        (Some(entry), Some(entry_type), None) if !entry_type.trim().is_empty() => {
            Some(package_file(directory, entry, "entryDll", "dll")?)
        }
        (None, None, native)
            if native.is_some()
                || !manifest.textures.is_empty()
                || manifest.content_pack_for.is_some() =>
        {
            None
        }
        _ => anyhow::bail!(
            "declare a native library, a managed entry, a content pack owner, or texture replacements"
        ),
    };
    let native = manifest
        .native
        .as_ref()
        .map(|native| -> Result<_> {
            ensure!(
                (1..=crate::native_target::ABI).contains(&native.abi),
                "unsupported native SDK ABI {}",
                native.abi
            );
            ensure!(
                !native.libraries.is_empty(),
                "declare at least one native library"
            );
            let libraries = native
                .libraries
                .iter()
                .map(|(name, file)| -> Result<_> {
                    let target = crate::native_target::Target::parse(name)?;
                    let file = package_file(directory, file, "native library", target.extension())?;
                    target.check_library(&file)?;
                    Ok((name.clone(), file))
                })
                .collect::<Result<_>>()?;
            Ok(NativePackage {
                abi: native.abi,
                libraries,
            })
        })
        .transpose()?;
    validate_dependencies(&manifest.dependencies)?;

    let mut targets = BTreeSet::new();
    let mut textures = Vec::new();
    for texture in &manifest.textures {
        let target = &texture.target;
        ensure!(
            target.len() <= 240
                && target.contains('/')
                && !target.to_ascii_lowercase().ends_with(".xnb")
                && target.split('/').all(|part| {
                    !part.is_empty()
                        && part != "."
                        && part != ".."
                        && part
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || b" ._-".contains(&byte))
                }),
            "invalid texture target {target:?}; use a Stardew asset name such as Portraits/Abigail"
        );
        ensure!(
            targets.insert(target.to_ascii_lowercase()),
            "duplicate texture target {target:?}"
        );
        textures.push(TextureReplacement {
            target: target.clone(),
            png: package_file(directory, &texture.png, "png", "png")
                .with_context(|| format!("texture {target}"))?,
        });
    }

    Ok(Mod {
        content_pack_for: manifest.content_pack_for.clone(),
        manifest,
        assembly,
        native,
        textures,
        manifest_path: path.to_owned(),
        compatibility: false,
        api_manifest: None,
    })
}

pub(crate) fn validate_dependencies(entries: &[Dependency]) -> Result<()> {
    let mut dependencies = BTreeSet::new();
    for dependency in entries {
        ensure!(
            valid_id(&dependency.id),
            "invalid dependency ID {:?}",
            dependency.id
        );
        ensure!(
            dependencies.insert(dependency.id.to_ascii_lowercase()),
            "duplicate dependency {}",
            dependency.id
        );
    }
    Ok(())
}

fn package_file(directory: &Path, entry: &Path, label: &str, extension: &str) -> Result<PathBuf> {
    ensure!(
        entry
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
            && entry
                .extension()
                .is_some_and(|actual| actual.eq_ignore_ascii_case(extension)),
        "{label} must be a relative .{extension} path inside the mod directory"
    );
    let assembly = directory
        .join(entry)
        .canonicalize()
        .with_context(|| format!("opening {}", entry.display()))?;
    ensure!(
        assembly.starts_with(directory) && assembly.is_file(),
        "{label} must resolve to a file inside the mod directory"
    );
    Ok(assembly)
}

#[cfg(feature = "desktop")]
pub(crate) fn package_info(directory: &Path) -> Result<(String, String, String, String, String)> {
    let manifest = read_mod(directory, &directory.join(MANIFEST))?.manifest;
    Ok((
        manifest.id,
        manifest.version.to_string(),
        manifest.name,
        manifest.description,
        manifest.author,
    ))
}

pub(crate) fn valid_id(id: &str) -> bool {
    id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

pub fn print_plan(plan: &Plan, list_mods: bool) {
    for message in &plan.diagnostics {
        eprintln!("[Juniboot] {message}");
    }
    if list_mods {
        for package in &plan.mods {
            println!("{} {}", package.id, package.version);
        }
    }
    eprintln!(
        "[Juniboot] {} ready, {} diagnostics | discover {:.2} ms | resolve {:.2} ms",
        plan.mods.len(),
        plan.diagnostics.len(),
        plan.discovery_time.as_secs_f64() * 1000.0,
        plan.resolution_time.as_secs_f64() * 1000.0
    );
}
