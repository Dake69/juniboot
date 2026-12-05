use std::env;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use crate::{RunArgs, assets, bake, mods, report};

#[cfg(windows)]
pub(crate) const GAME_EXE: &str = "Stardew Valley.exe";
#[cfg(not(windows))]
pub(crate) const GAME_EXE: &str = "Stardew Valley";
const BRIDGE: &str = "Juniboot.Bridge.dll";
const PLAN_ENV: &str = "JUNIBOOT_PLAN";
const HOOKS_ENV: &str = "DOTNET_STARTUP_HOOKS";
pub(crate) const READY_ENV: &str = "JUNIBOOT_LAUNCH_READY";
pub(crate) const NEXUS_API_KEY_ENV: &str = "JUNIBOOT_NEXUS_API_KEY";
#[cfg(windows)]
const HOOK_SEPARATOR: char = ';';
#[cfg(not(windows))]
const HOOK_SEPARATOR: char = ':';

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StartupPlan<'a> {
    protocol_version: u32,
    report_startup: bool,
    mods: &'a [mods::PlannedMod],
    receipt: &'a Path,
    #[serde(skip_serializing_if = "Option::is_none")]
    control_settings: Option<&'a Path>,
    #[serde(skip_serializing_if = "Option::is_none")]
    asset_bundle: Option<&'a Path>,
    #[serde(skip_serializing_if = "Option::is_none")]
    asset_errors: Option<&'a std::collections::BTreeMap<String, String>>,
}

pub(crate) fn child_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.env_remove(NEXUS_API_KEY_ENV);
    command
}

pub fn run(args: RunArgs) -> Result<i32> {
    let game_dir = game_directory(&args.game_dir)?;
    #[cfg(feature = "desktop")]
    if let Some(cache) = &args.smapi_cache {
        let mods = args
            .mods_dir
            .as_ref()
            .context("missing SMAPI mod directory")?
            .canonicalize()?;
        let mut command =
            crate::desktop::smapi::command(cache, &game_dir, &mods, &mut std::io::stderr())?;
        if let Some(profile) = &args.profile_dir {
            isolate_profile(&mut command, profile)?;
        }
        let status = command
            .args(args.game_args)
            .status()
            .context("launching bundled SMAPI")?;
        return Ok(status.code().unwrap_or(1));
    }
    if bake::is_baked(&game_dir) {
        ensure!(
            args.mods_dir.is_none()
                && args.bootstrap.is_none()
                && args.bake_cache.is_none()
                && !args.vanilla,
            "select the original Stardew installation to change the mod set or start a vanilla game"
        );
        return run_baked(args, &game_dir, None);
    }
    if let Some(cache) = &args.bake_cache {
        let plan = load_plan(&game_dir, args.mods_dir.as_deref(), args.compatible_mods)?;
        mods::print_plan(&plan, false);
        let tools = bake::Toolchain::load(args.tools_dir.as_deref())?;
        let baked = bake::cached(&game_dir, &plan, cache, &tools, args.asset_cache.as_deref())?;
        return run_baked(args, &game_directory(&baked)?, Some(&plan));
    }

    let executable = game_dir.join(GAME_EXE);
    let mut command = child_command(&executable);
    command.current_dir(&game_dir).args(args.game_args);
    if let Some(directory) = &args.profile_dir {
        isolate_profile(&mut command, directory)?;
    }

    let startup = if args.vanilla {
        None
    } else {
        let plan = load_plan(&game_dir, args.mods_dir.as_deref(), false)?;
        ensure!(
            !plan.mods.iter().any(|package| package.native.is_some()),
            "Rust mods need a baked Juniboot launch. Pass --bake-cache or use Play in the launcher."
        );
        mods::print_plan(&plan, false);

        let bridge = match args.bootstrap {
            Some(path) => path,
            None => env::current_exe()?.with_file_name(BRIDGE),
        };
        let bridge = bridge.canonicalize().with_context(|| {
            format!(
                "locating startup hook {} (see --bootstrap)",
                bridge.display()
            )
        })?;
        ensure!(
            bridge.is_file(),
            "startup hook {} is not a file",
            bridge.display()
        );
        let bridge_path = bridge.to_str().context("startup hook path must be UTF-8")?;
        ensure!(
            !bridge_path.contains(HOOK_SEPARATOR),
            "startup hook path contains the .NET hook separator {HOOK_SEPARATOR:?}"
        );

        let directory = tempfile::Builder::new().prefix("juniboot-").tempdir()?;
        let absolute_path = directory.path().canonicalize()?;
        let plan_path = absolute_path.join("plan.json");
        let receipt = absolute_path.join("completed");
        let visual = assets::prepare(
            &game_dir,
            &absolute_path,
            args.asset_cache.as_deref(),
            &plan.mods,
        )?;
        let control_settings = args
            .control_settings
            .as_ref()
            .map(std::path::absolute)
            .transpose()?;
        {
            let mut output = BufWriter::new(File::create(&plan_path)?);
            serde_json::to_writer(
                &mut output,
                &StartupPlan {
                    protocol_version: report::PROTOCOL_VERSION,
                    report_startup: args.report.is_some(),
                    mods: &plan.mods,
                    receipt: &receipt,
                    control_settings: control_settings.as_deref(),
                    asset_bundle: visual.bundle.as_deref(),
                    asset_errors: (!visual.errors.is_empty()).then_some(&visual.errors),
                },
            )
            .context("writing startup plan")?;
            output.flush().context("flushing startup plan")?;
        }

        let mut hooks = env::var_os(HOOKS_ENV).unwrap_or_default();
        if !hooks.is_empty() {
            hooks.push(HOOK_SEPARATOR.to_string());
        }
        hooks.push(bridge_path);
        command.env(HOOKS_ENV, hooks);
        command.env(PLAN_ENV, plan_path);
        Some((directory, receipt, plan))
    };

    let mut child = command
        .env_remove(READY_ENV)
        .spawn()
        .with_context(|| format!("launching {}", executable.display()))?;
    signal_ready();
    let status = child.wait().context("waiting for Stardew Valley")?;

    let bridge = match &startup {
        Some((_, receipt, _)) => report::Bridge::read(receipt),
        None => report::Bridge::NotUsed,
    };
    if let Some(path) = args.report {
        report::write(
            &path,
            startup.as_ref().map(|(_, _, plan)| plan),
            &bridge,
            status.code(),
        )
        .with_context(|| format!("writing startup report {}", path.display()))?;
    }

    Ok(exit_code(status, &bridge))
}

fn load_plan(game: &Path, mods_dir: Option<&Path>, compatibility: bool) -> Result<mods::Plan> {
    if let Some(directory) = mods_dir {
        return mods::plan(directory, compatibility);
    }
    let directory = game.join("JunibootMods");
    if directory.try_exists()? {
        mods::plan(&directory, compatibility)
    } else {
        Ok(mods::Plan::default())
    }
}

fn run_baked(args: RunArgs, game: &Path, plan: Option<&mods::Plan>) -> Result<i32> {
    let receipt_dir = tempfile::Builder::new()
        .prefix("juniboot-receipt-")
        .tempdir()?;
    let receipt = receipt_dir.path().canonicalize()?.join("completed");
    let mut command = child_command(game.join(GAME_EXE));
    command
        .current_dir(game)
        .args(args.game_args)
        .env("JUNIBOOT_BAKED_RECEIPT", &receipt);
    if let Some(settings) = args.control_settings {
        command.env("JUNIBOOT_BAKED_SETTINGS", std::path::absolute(settings)?);
    }
    if let Some(directory) = args.profile_dir {
        isolate_profile(&mut command, &directory)?;
    }
    let mut child = command
        .env_remove(READY_ENV)
        .spawn()
        .context("launching the baked Stardew game")?;
    signal_ready();
    let status = child.wait().context("waiting for the baked Stardew game")?;
    let bridge = report::Bridge::read(&receipt);
    if let Some(path) = args.report {
        report::write(&path, plan, &bridge, status.code())
            .with_context(|| format!("writing startup report {}", path.display()))?;
    }
    Ok(exit_code(status, &bridge))
}

fn signal_ready() {
    if let Some(ready) = env::var_os(READY_ENV)
        && let Err(error) = fs::write(ready, b"ready")
    {
        eprintln!("[Juniboot] Could not signal the game launch: {error}");
    }
}

fn exit_code(status: std::process::ExitStatus, bridge: &report::Bridge) -> i32 {
    if let report::Bridge::Incomplete { detail } = bridge {
        eprintln!("[Juniboot] Mod initialization did not complete: {detail}");
        if status.success() {
            return 1;
        }
    }
    status.code().unwrap_or(1)
}

pub(crate) fn game_directory(path: &Path) -> Result<PathBuf> {
    let path = path
        .canonicalize()
        .with_context(|| format!("opening game directory {}", path.display()))?;
    [
        path.clone(),
        path.join("Contents/MacOS"),
        path.join("Stardew Valley.app/Contents/MacOS"),
    ]
    .into_iter()
    .find(|directory| {
        directory.join("Stardew Valley.dll").is_file()
            && directory
                .join("Stardew Valley.runtimeconfig.json")
                .is_file()
            && directory.join(GAME_EXE).is_file()
    })
    .with_context(|| {
        format!(
            "{} does not contain the .NET Stardew Valley game files",
            path.display()
        )
    })
}

pub(crate) fn isolate_profile(command: &mut Command, directory: &Path) -> Result<()> {
    ensure!(
        cfg!(any(target_os = "macos", target_os = "linux")),
        "--profile-dir is available on macOS and Linux"
    );
    for (subdirectory, variable) in [("config", "XDG_CONFIG_HOME"), ("data", "XDG_DATA_HOME")] {
        let path = directory.join(subdirectory);
        fs::create_dir_all(&path)
            .with_context(|| format!("creating profile directory {}", path.display()))?;
        command.env(variable, path.canonicalize()?);
    }
    Ok(())
}
