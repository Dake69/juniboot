use std::borrow::Cow;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{assets, launch, mods, report};

const MARKER: &str = "Juniboot/build.json";
const BASE: &str = "Stardew Valley.dll";
const FORMAT: &str = "juniboot-baked-game-v4";
const TOOL_NAMES: [&str; 5] = [
    "Juniboot.Baker.dll",
    "Mono.Cecil.dll",
    "Juniboot.Bridge.dll",
    "Juniboot.Control.dll",
    "0Harmony.dll",
];

pub(crate) fn is_baked(game: &Path) -> bool {
    game.join(MARKER).is_file()
}

pub(crate) struct Toolchain([Cow<'static, [u8]>; TOOL_NAMES.len()]);

impl Toolchain {
    pub(crate) fn load(directory: Option<&Path>) -> Result<Self> {
        if let Some(directory) = directory {
            let files = TOOL_NAMES.map(|name| fs::read(directory.join(name)).map(Cow::Owned));
            let [baker, cecil, bridge, control, harmony] = files;
            return Ok(Self([
                baker.context("reading Juniboot.Baker.dll")?,
                cecil.context("reading Mono.Cecil.dll")?,
                bridge.context("reading Juniboot.Bridge.dll")?,
                control.context("reading Juniboot.Control.dll")?,
                harmony.context("reading 0Harmony.dll")?,
            ]));
        }
        #[cfg(feature = "desktop")]
        {
            Ok(Self([
                Cow::Borrowed(include_bytes!(concat!(
                    env!("OUT_DIR"),
                    "/Juniboot.Baker.dll"
                ))),
                Cow::Borrowed(include_bytes!(concat!(env!("OUT_DIR"), "/Mono.Cecil.dll"))),
                Cow::Borrowed(include_bytes!(concat!(
                    env!("OUT_DIR"),
                    "/Juniboot.Bridge.dll"
                ))),
                Cow::Borrowed(include_bytes!(concat!(
                    env!("OUT_DIR"),
                    "/Juniboot.Control.dll"
                ))),
                Cow::Borrowed(include_bytes!(concat!(env!("OUT_DIR"), "/0Harmony.dll"))),
            ]))
        }
        #[cfg(not(feature = "desktop"))]
        anyhow::bail!("provide --tools-dir with the built Juniboot baker and runtime assemblies");
    }
}

pub(crate) fn validate_package_json(
    game: &Path,
    tools: &Toolchain,
    paths: &[PathBuf],
) -> Result<()> {
    let root = game_root(game)?;
    let stage = tempfile::Builder::new()
        .prefix("juniboot-validate-")
        .tempdir()?;
    let snapshot = stage.path().join(game.strip_prefix(root)?);
    let content = assets::content_directory(game)
        .and_then(|path| path.strip_prefix(root).ok().map(Path::to_owned));
    let runtime = game_files(root, game, upstream_file)?;
    copy_files(
        root,
        stage.path(),
        runtime.iter().filter(|path| {
            content
                .as_ref()
                .is_none_or(|content| !path.starts_with(content))
        }),
    )?;
    fs::write(snapshot.join(BASE), &tools.0[0])?;
    fs::write(stage.path().join(TOOL_NAMES[2]), &tools.0[2])?;
    let arguments = stage.path().join("files.json");
    write_json(&arguments, &paths)?;
    let status = launch::child_command(snapshot.join(launch::GAME_EXE))
        .current_dir(snapshot)
        .env_remove("DOTNET_STARTUP_HOOKS")
        .arg("--validate-json")
        .arg(arguments)
        .status()
        .context("running package validation in Stardew's bundled .NET runtime")?;
    ensure!(status.success(), "package JSON validation failed");
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuildMarker {
    format: String,
    fingerprint: String,
    mods: Vec<String>,
    textures: usize,
}

struct Inputs<'a> {
    game_root: &'a Path,
    game_directory: &'a Path,
    native_files: Vec<PathBuf>,
    package_files: Vec<Vec<PathBuf>>,
    plan: &'a mods::Plan,
}

impl<'a> Inputs<'a> {
    fn new(game: &'a Path, plan: &'a mods::Plan) -> Result<Self> {
        plan.require_complete()?;
        ensure!(
            !is_baked(game),
            "select the original Stardew installation as the input"
        );
        let game_root = game_root(game)?;
        if plan.mods.iter().any(|package| package.native.is_some()) {
            let target = crate::native_target::Target::game(game)?;
            for package in &plan.mods {
                if let Some(native) = &package.native {
                    ensure!(
                        native.libraries.contains_key(target.0),
                        "{} has no Rust build for {}. Build that target in Mod Studio.",
                        package.id,
                        target.0
                    );
                }
            }
        }
        let uses_compatibility = plan.mods.iter().any(|package| package.compatibility);
        let native_files = game_files(game_root, game, |name| {
            uses_compatibility && upstream_file(name)
        })?;
        let package_files = plan
            .mods
            .iter()
            .map(|package| {
                if package.assembly.is_some()
                    || package.native.is_some()
                    || package.content_pack_for.is_some()
                {
                    files(&package.root, |path| {
                        package.compatibility
                            && path
                                .file_name()
                                .and_then(|name| name.to_str())
                                .is_some_and(upstream_file)
                    })
                } else {
                    Ok(package
                        .textures
                        .iter()
                        .map(|texture| texture.png.strip_prefix(&package.root).map(Path::to_owned))
                        .collect::<Result<_, _>>()?)
                }
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            game_root,
            game_directory: game,
            native_files,
            package_files,
            plan,
        })
    }

    fn check_destination(&self, destination: &Path) -> Result<()> {
        ensure!(
            !destination.starts_with(self.game_root),
            "build outside the original game directory"
        );
        ensure!(
            !self
                .plan
                .mods
                .iter()
                .any(|package| destination.starts_with(&package.root)),
            "build outside your mod package directories"
        );
        Ok(())
    }

    fn fingerprint(&self, tools: &Toolchain) -> Result<String> {
        let mut hash = Sha256::new();
        hash.update(FORMAT);
        for bytes in &tools.0 {
            hash.update(Sha256::digest(bytes));
        }
        hash.update(serde_json::to_vec(&self.plan.mods)?);
        fingerprint_files(&mut hash, self.game_root, &self.native_files)?;
        for (package, files) in self.plan.mods.iter().zip(&self.package_files) {
            hash.update([u8::from(package.load_from_disk)]);
            fingerprint_files(&mut hash, &package.root, files)?;
        }
        Ok(format!("{:x}", hash.finalize()))
    }
}

pub(crate) fn standalone(
    game: &Path,
    plan: &mods::Plan,
    destination: &Path,
    tools: &Toolchain,
    asset_cache: Option<&Path>,
) -> Result<PathBuf> {
    let inputs = Inputs::new(game, plan)?;
    let destination = destination_path(destination)?;
    inputs.check_destination(&destination)?;
    let asset_cache = checked_asset_cache(&inputs, asset_cache)?;
    let key = inputs.fingerprint(tools)?;
    publish(
        &inputs,
        &destination,
        &key,
        tools,
        asset_cache.as_deref(),
        false,
    )?;
    Ok(destination)
}

pub(crate) fn cached(
    game: &Path,
    plan: &mods::Plan,
    cache: &Path,
    tools: &Toolchain,
    asset_cache: Option<&Path>,
) -> Result<PathBuf> {
    let inputs = Inputs::new(game, plan)?;
    let cache = destination_path(cache)?;
    inputs.check_destination(&cache)?;
    let asset_cache = checked_asset_cache(&inputs, asset_cache)?;
    let key = inputs.fingerprint(tools)?;
    let name = if game != inputs.game_root {
        "Stardew Valley.app"
    } else {
        "Stardew Valley"
    };
    let destination = destination_path(&cache.join(&key[..24]).join(name))?;
    inputs.check_destination(&destination)?;
    if matches_build(&destination, &key) {
        eprintln!("[Juniboot Bake] Reusing {}", destination.display());
    } else {
        publish(
            &inputs,
            &destination,
            &key,
            tools,
            asset_cache.as_deref(),
            true,
        )?;
    }
    Ok(destination)
}

fn checked_asset_cache(inputs: &Inputs, cache: Option<&Path>) -> Result<Option<PathBuf>> {
    cache
        .map(|cache| {
            let cache = destination_path(cache)?;
            inputs.check_destination(&cache)?;
            Ok(cache)
        })
        .transpose()
}

fn upstream_file(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("stardewmoddingapi") || name.starts_with("smapi.toolkit")
}

fn matches_build(destination: &Path, key: &str) -> bool {
    launch::game_directory(destination)
        .and_then(|game| {
            Ok(serde_json::from_slice::<BuildMarker>(&fs::read(
                game.join(MARKER),
            )?)?)
        })
        .is_ok_and(|marker| marker.format == FORMAT && marker.fingerprint == key)
}

fn publish(
    inputs: &Inputs,
    destination: &Path,
    key: &str,
    tools: &Toolchain,
    asset_cache: Option<&Path>,
    reuse: bool,
) -> Result<()> {
    if destination.try_exists()? {
        ensure!(
            reuse && matches_build(destination, key),
            "destination already exists: {}",
            destination.display()
        );
        return Ok(());
    }
    let start = Instant::now();
    eprintln!("[Juniboot Bake] Building {}", destination.display());
    let parent = destination.parent().context("missing output parent")?;
    fs::create_dir_all(parent)?;
    let stage = tempfile::Builder::new()
        .prefix(".juniboot-bake-")
        .tempdir_in(parent)?;
    let mac_bundle = inputs.game_directory != inputs.game_root;
    let snapshot = stage.path().join(if mac_bundle {
        "Stardew Valley.app"
    } else {
        "Stardew Valley"
    });
    fs::create_dir(&snapshot)?;
    let game = snapshot.join(inputs.game_directory.strip_prefix(inputs.game_root)?);
    let content = assets::content_directory(inputs.game_directory)
        .and_then(|path| path.strip_prefix(inputs.game_root).ok().map(Path::to_owned));
    let (content_files, runtime_files): (Vec<_>, Vec<_>) =
        inputs.native_files.iter().partition(|path| {
            content
                .as_ref()
                .is_some_and(|content| path.starts_with(content))
        });
    copy_files(inputs.game_root, &snapshot, runtime_files)?;
    bake_managed(inputs, &game, stage.path(), tools)?;
    copy_files(inputs.game_root, &snapshot, content_files)?;
    copy_baked_package_assets(inputs, &game)?;
    let textures = assets::bake_into(inputs.game_directory, &game, asset_cache, &inputs.plan.mods)?;
    bake_tiled_maps(inputs, &game, asset_cache)?;
    bake_package_textures(inputs, &game, asset_cache)?;
    ensure!(
        inputs.fingerprint(tools)? == key,
        "game or mods changed during the build; launch again"
    );

    let marker = BuildMarker {
        format: FORMAT.to_owned(),
        fingerprint: key.to_owned(),
        mods: inputs
            .plan
            .mods
            .iter()
            .map(|package| format!("{} {}", package.id, package.version))
            .collect(),
        textures,
    };
    write_json(&game.join(MARKER), &marker)?;
    if cfg!(target_os = "macos") && mac_bundle {
        write_app_entry(&game)?;
        sign_mac_bundle(&snapshot)?;
    }
    if let Err(error) = fs::rename(&snapshot, destination)
        && (!reuse || !matches_build(destination, key))
    {
        return Err(error).context("publishing the baked game");
    }
    eprintln!(
        "[Juniboot Bake] Ready: {} mods, {textures} textures in {:.2}s at {}",
        inputs.plan.mods.len(),
        start.elapsed().as_secs_f64(),
        destination.display()
    );
    Ok(())
}

fn bake_tiled_maps(inputs: &Inputs<'_>, game: &Path, cache: Option<&Path>) -> Result<()> {
    let start = Instant::now();
    let mut compiled = 0;
    let mut deferred_errors = 0;
    let mut hits = 0;
    let cache = asset_cache_directory(cache, "tbin-v1")?;
    for (index, (package, files)) in inputs
        .plan
        .mods
        .iter()
        .zip(&inputs.package_files)
        .enumerate()
    {
        if !package.compatibility && package.native.is_none() {
            continue;
        }
        let package_index = index.to_string();
        let staged = game.join("Juniboot/Packages").join(&package_index);
        let output = game.join("Juniboot/Tiled").join(&package_index);
        for path in files.iter().filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("tmx"))
        }) {
            let destination = output.join(path);
            fs::create_dir_all(destination.parent().context("missing map directory")?)?;
            let mut filename = destination.into_os_string();
            let source = staged.join(path);
            match crate::tiled::cached_compile(&source, cache.as_deref()) {
                Ok((bytes, cached)) => {
                    hits += usize::from(cached);
                    filename.push(".tbin");
                    fs::write(&filename, bytes)?;
                    compiled += 1;
                }
                Err(error) => {
                    // Report errors when the mod requests the map so unused optional maps don't block an entire profile.
                    filename.push(".error");
                    fs::write(&filename, format!("{error:#}"))?;
                    deferred_errors += 1;
                }
            }
        }
    }
    if compiled + deferred_errors > 0 {
        eprintln!(
            "[Juniboot Bake] Prepared {compiled} TMX maps in {:.2} ms ({hits} cached, {deferred_errors} unavailable)",
            start.elapsed().as_secs_f64() * 1000.0
        );
    }
    Ok(())
}

fn bake_package_textures(inputs: &Inputs<'_>, game: &Path, cache: Option<&Path>) -> Result<()> {
    let start = Instant::now();
    let mut jobs = Vec::new();
    for (index, (package, files)) in inputs
        .plan
        .mods
        .iter()
        .zip(&inputs.package_files)
        .enumerate()
    {
        if !package.compatibility && package.native.is_none() {
            continue;
        }
        let package_index = index.to_string();
        let package_dir = game.join("Juniboot/Packages").join(&package_index);
        let texture_dir = game.join("Juniboot/Textures").join(&package_index);
        for path in files.iter().filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        }) {
            let mut destination = texture_dir.join(path).into_os_string();
            destination.push(".rgba.deflate");
            jobs.push((package_dir.join(path), PathBuf::from(destination)));
        }
    }
    if jobs.is_empty() {
        return Ok(());
    }

    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4)
        .min(jobs.len());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let cache = asset_cache_directory(cache, "package-rgba-v1")?;
    let (compiled, hits) = std::thread::scope(|scope| {
        let jobs = &jobs;
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let next = &next;
                let cache = cache.as_deref();
                scope.spawn(move || {
                    let mut compiled = 0;
                    let mut hits = 0;
                    while let Some((source, destination)) =
                        jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        // Leave unusual files to the runtime's normal PNG loader.
                        if let Ok((pixels, cached)) = assets::cached_package_texture(source, cache)
                        {
                            hits += usize::from(cached);
                            fs::create_dir_all(
                                destination.parent().context("missing texture directory")?,
                            )?;
                            fs::write(destination, pixels)?;
                            compiled += 1;
                        }
                    }
                    Ok::<_, anyhow::Error>((compiled, hits))
                })
            })
            .collect();

        handles.into_iter().try_fold((0, 0), |total, worker| {
            let (compiled, hits) = worker
                .join()
                .expect("texture preparation worker panicked")?;
            Ok::<_, anyhow::Error>((total.0 + compiled, total.1 + hits))
        })
    })?;
    eprintln!(
        "[Juniboot Bake] Prepared {compiled}/{} package textures in {:.2} ms ({hits} cached)",
        jobs.len(),
        start.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}

fn asset_cache_directory(cache: Option<&Path>, kind: &str) -> Result<Option<PathBuf>> {
    cache
        .map(|root| {
            let directory = root.join(kind);
            fs::create_dir_all(&directory)?;
            Ok(directory)
        })
        .transpose()
}

pub(crate) fn game_root(game: &Path) -> Result<&Path> {
    if game.ends_with("Contents/MacOS") {
        game.ancestors()
            .nth(2)
            .context("invalid macOS bundle layout")
    } else {
        Ok(game)
    }
}

pub(crate) fn game_files(
    root: &Path,
    game: &Path,
    skip_name: impl Fn(&str) -> bool,
) -> Result<Vec<PathBuf>> {
    let binary_dir = game.strip_prefix(root)?;
    files(root, |relative| {
        let in_game_root =
            relative.parent() == Some(Path::new("")) || relative.parent() == Some(binary_dir);
        in_game_root
            && relative
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    matches!(
                        name,
                        "Mods"
                            | "JunibootMods"
                            | "Juniboot"
                            | "Saves"
                            | "save-backups"
                            | "smapi-internal"
                    ) || skip_name(name)
                })
    })
}

pub(crate) fn sign_mac_bundle(bundle: &Path) -> Result<()> {
    let status = launch::child_command("codesign")
        .args(["--deep", "--force", "--sign", "-", "--timestamp=none"])
        .arg(bundle)
        .status()
        .context("signing the local macOS game bundle")?;
    ensure!(status.success(), "could not sign the local game bundle");
    Ok(())
}

#[cfg(unix)]
fn write_app_entry(game: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let wrapper = game.join("JunibootStardew");
    fs::write(
        &wrapper,
        b"#!/bin/sh\ncd \"$(dirname \"$0\")\" || exit 1\nexec './Stardew Valley' \"$@\"\n",
    )?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))?;
    let status = launch::child_command("plutil")
        .args([
            "-replace",
            "CFBundleExecutable",
            "-string",
            "JunibootStardew",
        ])
        .arg(game.join("../Info.plist"))
        .status()
        .context("setting the macOS launch executable")?;
    ensure!(
        status.success(),
        "could not set the macOS launch executable"
    );
    Ok(())
}

#[cfg(not(unix))]
fn write_app_entry(_game: &Path) -> Result<()> {
    unreachable!("macOS has a Unix file system");
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Resource<'a> {
    name: String,
    path: &'a Path,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BakedMod<'a> {
    id: &'a str,
    name: &'a str,
    version: &'a semver::Version,
    requires: &'a [String],
    entry_type: Option<&'a str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    compatibility: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_pack_for: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    api_manifest: Option<&'a mods::compatibility::ApiManifest>,
    #[serde(skip_serializing_if = "Option::is_none")]
    package_path: Option<PathBuf>,
    assembly: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    native: Option<mods::NativePackage>,
    embedded_entry: Option<String>,
}

fn bake_managed(inputs: &Inputs, game: &Path, stage: &Path, tools: &Toolchain) -> Result<()> {
    for (name, bytes) in TOOL_NAMES.iter().zip(tools.0.iter()) {
        fs::write(stage.join(name), bytes)?;
    }
    let base = stage.join(BASE);
    let output = stage.join("Baked.dll");
    let plan_path = stage.join("plan.json");
    let tools_paths = TOOL_NAMES.map(|name| stage.join(name));
    let mut resources = vec![
        Resource {
            name: "Juniboot.Baked.Bridge".into(),
            path: &tools_paths[2],
        },
        Resource {
            name: "Juniboot.Baked.Control".into(),
            path: &tools_paths[3],
        },
        Resource {
            name: "Juniboot.Baked.Harmony".into(),
            path: &tools_paths[4],
        },
        Resource {
            name: "Juniboot.Baked.Plan".into(),
            path: &plan_path,
        },
    ];
    let mut mods = Vec::new();
    let mut compatibility = Vec::new();
    for (index, (package, files)) in inputs
        .plan
        .mods
        .iter()
        .zip(&inputs.package_files)
        .enumerate()
    {
        let private = Path::new("Juniboot/Packages").join(index.to_string());
        let mut record = BakedMod {
            id: &package.id,
            name: &package.name,
            version: &package.version,
            requires: &package.requires,
            entry_type: package.entry_type.as_deref(),
            compatibility: package.compatibility,
            content_pack_for: package.content_pack_for.as_deref(),
            api_manifest: package.api_manifest.as_ref(),
            package_path: (package.compatibility
                || package.native.is_some()
                || package.content_pack_for.is_some())
            .then(|| private.clone()),
            assembly: None,
            native: package
                .native
                .as_ref()
                .map(|native| -> Result<_> {
                    let libraries = native
                        .libraries
                        .iter()
                        .map(|(target, path)| {
                            Ok((
                                target.clone(),
                                private.join(path.strip_prefix(&package.root)?),
                            ))
                        })
                        .collect::<Result<_>>()?;
                    Ok(mods::NativePackage {
                        abi: native.abi,
                        libraries,
                    })
                })
                .transpose()?,
            embedded_entry: None,
        };
        if let Some(assembly) = &package.assembly {
            record.assembly = Some(private.join(assembly.strip_prefix(&package.root)?));
            if package.compatibility {
                let staged = game.join(&private);
                let managed = files.iter().filter(|file| is_dll(file));
                copy_files(&package.root, &staged, managed.clone())?;
                compatibility.extend(managed.map(|file| staged.join(file)));
            }
            if !package.load_from_disk {
                let name = format!("Juniboot.Baked.Mod.{index}");
                resources.push(Resource {
                    name: name.clone(),
                    path: assembly,
                });
                record.embedded_entry = Some(name);
            }
        }
        mods.push(record);
    }
    write_json(
        &plan_path,
        &serde_json::json!({ "protocolVersion": report::PROTOCOL_VERSION, "mods": mods }),
    )?;
    let arguments = stage.join("bake.json");
    write_json(
        &arguments,
        &serde_json::json!({ "Game": base, "Output": output, "Resources": resources, "Compatibility": compatibility }),
    )?;

    // The copied apphost supplies the matching .NET runtime, including on Apple Silicon with Rosetta.
    fs::rename(game.join(BASE), &base)?;
    fs::copy(&tools_paths[0], game.join(BASE))?;
    let status = launch::child_command(game.join(launch::GAME_EXE))
        .current_dir(game)
        .env_remove("DOTNET_STARTUP_HOOKS")
        .arg(&arguments)
        .status()
        .context("running the baker in Stardew's bundled .NET runtime")?;
    ensure!(
        status.success() && output.is_file(),
        "could not embed Juniboot in Stardew"
    );
    fs::remove_file(game.join(BASE))?;
    fs::rename(output, game.join(BASE))?;
    Ok(())
}

fn is_dll(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
}

fn copy_baked_package_assets(inputs: &Inputs, game: &Path) -> Result<()> {
    for (index, (package, files)) in inputs
        .plan
        .mods
        .iter()
        .zip(&inputs.package_files)
        .enumerate()
    {
        let already_staged_dlls = package.compatibility && package.assembly.is_some();
        if package.assembly.is_some()
            || package.native.is_some()
            || package.content_pack_for.is_some()
        {
            let remaining = files
                .iter()
                .filter(|file| !(already_staged_dlls && is_dll(file)));
            copy_files(
                &package.root,
                &game.join("Juniboot/Packages").join(index.to_string()),
                remaining,
            )?;
        }
    }
    Ok(())
}

pub(crate) fn destination_path(path: &Path) -> Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let parent = absolute
        .ancestors()
        .find(|ancestor| ancestor.exists())
        .context("no existing output parent")?;
    let suffix = absolute.strip_prefix(parent)?;
    ensure!(
        !suffix
            .components()
            .any(|part| matches!(part, Component::ParentDir)),
        "invalid output path"
    );
    Ok(parent.canonicalize()?.join(suffix))
}

pub(crate) fn files(root: &Path, skip: impl Fn(&Path) -> bool) -> Result<Vec<PathBuf>> {
    let mut directories = vec![PathBuf::new()];
    let mut found = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(root.join(&directory))? {
            let entry = entry?;
            let relative = directory.join(entry.file_name());
            if skip(&relative) {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_dir() {
                directories.push(relative);
            } else if kind.is_file() {
                found.push(relative);
            } else if kind.is_symlink() {
                let target = entry.path().canonicalize()?;
                ensure!(
                    target.starts_with(root) && target.is_file(),
                    "unsupported symlink {}",
                    entry.path().display()
                );
                found.push(relative);
            }
        }
    }
    found.sort_unstable();
    Ok(found)
}

pub(crate) fn copy_files<'a>(
    from: &Path,
    to: &Path,
    files: impl IntoIterator<Item = &'a PathBuf>,
) -> Result<()> {
    let mut previous = None;
    for relative in files {
        let destination = to.join(relative);
        let parent = relative.parent().context("file has no parent")?;
        if previous != Some(parent) {
            fs::create_dir_all(to.join(parent))?;
            previous = Some(parent);
        }
        fs::copy(from.join(relative), &destination)
            .with_context(|| format!("copying {}", from.join(relative).display()))?;
    }
    Ok(())
}

pub(crate) fn fingerprint_files(hash: &mut Sha256, root: &Path, files: &[PathBuf]) -> Result<()> {
    for relative in files {
        let metadata = fs::metadata(root.join(relative))?;
        let modified = metadata
            .modified()?
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        hash.update(relative.as_os_str().as_encoded_bytes());
        hash.update([0]);
        hash.update(metadata.len().to_le_bytes());
        hash.update(modified.as_nanos().to_le_bytes());
    }
    Ok(())
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    fs::create_dir_all(path.parent().context("missing output parent")?)?;
    let mut file = BufWriter::new(fs::File::create(path)?);
    serde_json::to_writer(&mut file, value)?;
    file.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_changes_when_a_package_file_changes() {
        let root = tempfile::tempdir().unwrap();
        let file = PathBuf::from("entry.dll");
        fs::write(root.path().join(&file), b"one").unwrap();
        let hash = || {
            let mut md = Sha256::new();
            fingerprint_files(&mut md, root.path(), std::slice::from_ref(&file)).unwrap();
            md.finalize()
        };
        let first = hash();
        assert_eq!(first, hash());
        fs::write(root.path().join(&file), b"second version").unwrap();
        assert_ne!(first, hash());
    }

    #[cfg(unix)]
    #[test]
    fn an_output_symlink_cannot_point_inside_the_game() {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("game");
        fs::create_dir(&game).unwrap();
        let game = game.canonicalize().unwrap();
        let link = root.path().join("link");
        std::os::unix::fs::symlink(&game, &link).unwrap();
        let plan = mods::Plan::default();
        let inputs = Inputs::new(&game, &plan).unwrap();
        let output = destination_path(&link.join("Stardew.app")).unwrap();
        assert!(inputs.check_destination(&output).is_err());
        assert!(!game.join("Stardew.app").exists());
    }
}
