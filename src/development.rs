use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, ensure};
use clap::Args;
use serde::Serialize;

use crate::{assets, bake, launch, mods, tiled};

#[derive(Args)]
pub(crate) struct DevArgs {
    /// Original Stardew game directory.
    #[arg(long)]
    game_dir: PathBuf,
    /// Directory containing the packages to develop.
    #[arg(long)]
    mods_dir: PathBuf,
    /// Store the local build, save, settings and diagnostics here.
    #[arg(long)]
    workspace: PathBuf,
    /// Directory containing the managed tools when they are not embedded.
    #[arg(long)]
    tools_dir: Option<PathBuf>,
    /// Validate package dependencies and resource inputs without opening the game.
    #[arg(long)]
    check: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp(u64, SystemTime);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Change<'a> {
    package: &'a str,
    path: String,
    file: Option<String>,
    prepared: Option<String>,
}

type Snapshot = BTreeMap<(usize, PathBuf), Stamp>;

pub(crate) fn run(args: DevArgs) -> Result<i32> {
    let game = launch::game_directory(&args.game_dir)?;
    let mods_dir = args.mods_dir.canonicalize()?;
    let workspace = bake::destination_path(&args.workspace)?;
    let plan = mods::plan(&mods_dir, true)?;
    mods::print_plan(&plan, false);
    plan.require_complete()?;
    ensure!(
        !workspace.starts_with(bake::game_root(&game)?) && !workspace.starts_with(&mods_dir),
        "Choose a workspace outside the game and mod directories"
    );
    ensure!(
        !plan.mods.is_empty(),
        "No mods were found in {}",
        mods_dir.display()
    );
    let mut previous = snapshot(&plan)?;
    if args.check {
        let mut json = Vec::new();
        for (index, file) in previous.keys() {
            let package = &plan.mods[*index];
            if !package.compatibility || !watchable(file) {
                continue;
            }
            let source = package.root.join(file);
            let result = match extension(file).as_str() {
                "tmx" => tiled::compile(&source).map(|_| ()),
                "png" => assets::validate_package_texture(&source),
                "json" => {
                    json.push(source);
                    continue;
                }
                _ => continue,
            };
            result.with_context(|| format!("validating {}/{}", package.id, file.display()))?;
        }
        if !json.is_empty() {
            bake::validate_package_json(
                &game,
                &bake::Toolchain::load(args.tools_dir.as_deref())?,
                &json,
            )?;
        }
        println!("[Juniboot Dev] Package manifests and resource inputs validated.");
        return Ok(0);
    }

    fs::create_dir_all(&workspace)?;
    let queue = tempfile::Builder::new()
        .prefix("changes-")
        .tempdir_in(&workspace)?;
    let queue_path = queue.path().canonicalize()?;
    let executable = std::env::current_exe()?;
    let mut launch = Command::new(executable);
    launch
        .arg("run")
        .arg("--game-dir")
        .arg(game)
        .arg("--mods-dir")
        .arg(mods_dir)
        .arg("--compatible-mods")
        .arg("--bake-cache")
        .arg(workspace.join("builds"))
        .arg("--asset-cache")
        .arg(workspace.join("assets"))
        .arg("--profile-dir")
        .arg(workspace.join("profile"))
        .arg("--control-settings")
        .arg(workspace.join("settings.json"))
        .env("JUNIBOOT_DEV_QUEUE", &queue_path);
    if let Some(tools_dir) = &args.tools_dir {
        launch.arg("--tools-dir").arg(tools_dir);
    }
    let mut game_process = launch.spawn().context("starting the development game")?;

    let mut sequence = 0u64;
    let mut warned = BTreeSet::new();
    loop {
        if let Some(status) = game_process.try_wait()? {
            return Ok(status.code().unwrap_or(1));
        }
        thread::sleep(Duration::from_millis(450));
        let current = match snapshot(&plan) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                eprintln!("[Juniboot Dev] Could not scan changes: {error:#}");
                continue;
            }
        };
        let paths: BTreeSet<_> = previous.keys().chain(current.keys()).collect();
        for (index, path) in paths {
            let key = (*index, path.clone());
            if current.get(&key) == previous.get(&key) {
                continue;
            }
            let package = &plan.mods[*index];
            if !package.compatibility || !watchable(path) {
                if warned.insert(key) {
                    eprintln!(
                        "[Juniboot Dev] Restart to apply {}/{}",
                        package.id,
                        path.display()
                    );
                }
                continue;
            }
            sequence += 1;
            if let Err(error) = publish(
                &queue_path,
                sequence,
                package,
                path,
                current.contains_key(&key),
            ) {
                eprintln!(
                    "[Juniboot Dev] Could not reload {}/{}: {error:#}",
                    package.id,
                    path.display()
                );
            }
        }
        previous = current;
    }
}

fn snapshot(plan: &mods::Plan) -> Result<Snapshot> {
    let mut result = BTreeMap::new();
    for (index, package) in plan.mods.iter().enumerate() {
        for path in bake::files(&package.root, |_| false)? {
            let metadata = match fs::metadata(package.root.join(&path)) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            };
            result.insert((index, path), Stamp(metadata.len(), metadata.modified()?));
        }
    }
    Ok(result)
}

fn watchable(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|part| part.to_str())
        .unwrap_or_default();
    matches!(extension(path).as_str(), "json" | "png" | "tmx" | "tbin")
        && ![
            "config.json",
            "content.json",
            "manifest.json",
            "juniboot.json",
        ]
        .iter()
        .any(|entry| name.eq_ignore_ascii_case(entry))
        && !path.starts_with("i18n")
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn prepare_resource(path: &Path, kind: &str) -> Result<Option<(Vec<u8>, &'static str)>> {
    match kind {
        "tmx" => Ok(Some((tiled::compile(path)?, "tbin"))),
        "png" => Ok(Some((assets::prepare_package_texture(path)?, "rgba"))),
        _ => Ok(None),
    }
}

fn publish(
    queue: &Path,
    sequence: u64,
    package: &mods::PlannedMod,
    path: &Path,
    exists: bool,
) -> Result<()> {
    let prefix = format!("{sequence:016}");
    let relative = path
        .to_str()
        .context("asset path is not UTF-8")?
        .replace('\\', "/");
    let mut change = Change {
        package: &package.id,
        path: relative,
        file: None,
        prepared: None,
    };
    if exists {
        let source = package.root.join(path);
        let canonical = source.canonicalize()?;
        ensure!(
            canonical.starts_with(&package.root),
            "asset left the mod directory"
        );

        let kind = extension(path);
        let decoded = prepare_resource(&canonical, &kind)?;
        let payload = format!("{prefix}.{kind}");
        let mut data = tempfile::NamedTempFile::new_in(queue)?;
        std::io::copy(&mut File::open(&canonical)?, &mut data)?;
        data.persist(queue.join(&payload))?;
        change.file = Some(payload);
        if let Some((bytes, suffix)) = decoded {
            let ready = format!("{prefix}.prepared.{suffix}");
            fs::write(queue.join(&ready), bytes)?;
            change.prepared = Some(ready);
        }
    }

    let mut command = tempfile::NamedTempFile::new_in(queue)?;
    {
        let mut output = BufWriter::new(command.as_file_mut());
        serde_json::to_writer(&mut output, &change)?;
        output.flush()?;
    }
    command.persist(queue.join(format!("{prefix}.change")))?;
    println!("[Juniboot Dev] Queued {}/{}", package.id, path.display());
    Ok(())
}
