mod assets;
mod auth;
mod bake;
#[cfg(feature = "desktop")]
mod desktop;
mod development;
mod launch;
mod mods;
mod native_target;
mod report;
mod studio;
mod tiled;

use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(version, about = "Experimental Stardew Valley mod loader")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[cfg(feature = "desktop")]
    /// Open the Juniboot desktop launcher.
    Desktop,
    /// Sign in, link Steam, or check access to Stardew Valley.
    Account(auth::AccountArgs),
    /// Inspect mod manifests and print the load order without running mod code.
    Scan {
        #[arg(long, value_name = "DIR")]
        mods_dir: PathBuf,
        /// Output the load plan and structured diagnostics as JSON.
        #[arg(long)]
        json: bool,
        /// Include original SMAPI code manifests in the Juniboot plan.
        #[arg(long)]
        compatible_mods: bool,
    },
    /// Launch Stardew Valley, optionally with Juniboot mods.
    Run(RunArgs),
    /// Validate a development profile or watch resources while Stardew runs.
    Dev(development::DevArgs),
    /// Create, check, and build native Rust mods.
    Studio(studio::StudioArgs),
    /// Build a local copy of Stardew with a Juniboot profile integrated into it.
    Bake {
        #[arg(long, value_name = "DIR")]
        game_dir: PathBuf,
        #[arg(long, value_name = "DIR")]
        mods_dir: PathBuf,
        #[arg(long, value_name = "DIR")]
        output: PathBuf,
        #[arg(long, value_name = "DIR")]
        tools_dir: Option<PathBuf>,
        #[arg(long, value_name = "DIR")]
        asset_cache: Option<PathBuf>,
        /// Adapt supported original SMAPI code mods to Juniboot.
        #[arg(long)]
        compatible_mods: bool,
    },
}

#[derive(Args)]
struct RunArgs {
    /// Stardew Valley directory or macOS .app bundle.
    #[arg(long, value_name = "DIR")]
    game_dir: PathBuf,
    /// Mod packages directory. Defaults to JunibootMods inside the game directory.
    #[arg(long, value_name = "DIR", conflicts_with = "vanilla")]
    mods_dir: Option<PathBuf>,
    /// Startup hook DLL. Defaults to Juniboot.Bridge.dll beside the launcher.
    #[arg(long, value_name = "DLL", conflicts_with = "vanilla")]
    bootstrap: Option<PathBuf>,
    /// Enable Juniboot Control and store its settings in this file.
    #[arg(long, value_name = "FILE", conflicts_with = "vanilla")]
    control_settings: Option<PathBuf>,
    /// Cache compiled texture replacements for subsequent launches.
    #[arg(long, value_name = "DIR", conflicts_with = "vanilla")]
    asset_cache: Option<PathBuf>,
    /// Reuse a local baked game from this directory, or build it before launching.
    #[arg(long, value_name = "DIR", conflicts_with_all = ["vanilla", "bootstrap"])]
    bake_cache: Option<PathBuf>,
    /// Launch the same packages through a cached copy of the bundled SMAPI game.
    #[cfg(feature = "desktop")]
    #[arg(long, value_name = "DIR", requires = "mods_dir", conflicts_with_all = [
        "vanilla", "bootstrap", "bake_cache", "control_settings", "report", "asset_cache"
    ])]
    smapi_cache: Option<PathBuf>,
    /// Adapt supported original SMAPI code mods to Juniboot.
    #[arg(long, requires = "bake_cache")]
    compatible_mods: bool,
    /// Directory containing the baker and runtime assemblies for a CLI bake.
    #[arg(long, value_name = "DIR", requires = "bake_cache")]
    tools_dir: Option<PathBuf>,
    /// Use a separate XDG config/data directory on macOS or Linux.
    #[arg(long, value_name = "DIR")]
    profile_dir: Option<PathBuf>,
    /// Start the base game directly for a performance baseline.
    #[arg(long)]
    vanilla: bool,
    /// Save a JSON startup report after the game exits.
    #[arg(long, value_name = "FILE")]
    report: Option<PathBuf>,
    /// Arguments forwarded to Stardew Valley after --.
    #[arg(last = true)]
    game_args: Vec<OsString>,
}

fn run() -> Result<i32> {
    match Cli::parse().command {
        Some(Command::Scan {
            mods_dir,
            json,
            compatible_mods,
        }) => {
            let plan = mods::plan(&mods_dir, compatible_mods)?;
            if json {
                mods::print_json(&plan)?;
            } else {
                mods::print_plan(&plan, true);
            }
            Ok(0)
        }
        Some(Command::Account(args)) => auth::run(args),
        Some(Command::Run(args)) => launch::run(args),
        Some(Command::Dev(args)) => development::run(args),
        Some(Command::Studio(args)) => studio::run(args),
        Some(Command::Bake {
            game_dir,
            mods_dir,
            output,
            tools_dir,
            asset_cache,
            compatible_mods,
        }) => {
            let game = launch::game_directory(&game_dir)?;
            let plan = mods::plan(&mods_dir, compatible_mods)?;
            mods::print_plan(&plan, false);
            bake::standalone(
                &game,
                &plan,
                &output,
                &bake::Toolchain::load(tools_dir.as_deref())?,
                asset_cache.as_deref(),
            )?;
            Ok(0)
        }
        #[cfg(feature = "desktop")]
        Some(Command::Desktop) | None => {
            desktop::run()?;
            Ok(0)
        }
        #[cfg(not(feature = "desktop"))]
        None => {
            use clap::CommandFactory;
            Cli::command().print_help()?;
            println!();
            Ok(0)
        }
    }
}

fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("[Juniboot] {error:#}");
            std::process::exit(1);
        }
    }
}
