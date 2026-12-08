use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::{
    AppState, UiResult, Workspace, begin_launch, game, show_directory, supports_isolation, worker,
};
use crate::native_target::Target;
use crate::studio::{self, Build, Document, Project, Template};

fn projects(state: &Workspace) -> PathBuf {
    state.root.join("studio/projects")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StudioCatalog {
    projects: Vec<Project>,
    game_target: Option<String>,
    game_error: Option<String>,
    toolchain_target: String,
}

fn game_target(state: &Workspace) -> Result<(game::Install, Target)> {
    let catalog = state.catalog()?.clone();
    let install = game::installed(&catalog)?;
    let target = Target::game(&install.path)?;
    Ok((install, target))
}

#[tauri::command]
pub(super) async fn studio_catalog(state: AppState<'_>) -> UiResult<StudioCatalog> {
    let state = Arc::clone(&state);
    worker(move || {
        let (game_target, game_error) = match game_target(&state) {
            Ok((_, target)) => (Some(target.0.to_owned()), None),
            Err(error) => (None, Some(format!("{error:#}"))),
        };
        Ok(StudioCatalog {
            projects: studio::projects(&projects(&state))?,
            game_target,
            game_error,
            toolchain_target: format!(
                "{}-{}",
                std::env::consts::ARCH,
                if cfg!(target_os = "macos") {
                    "apple-darwin"
                } else if cfg!(windows) {
                    "pc-windows-msvc"
                } else {
                    "unknown-linux-gnu"
                }
            ),
        })
    })
    .await
}

#[tauri::command]
pub(super) async fn studio_create(
    state: AppState<'_>,
    id: String,
    name: String,
    template: Template,
) -> UiResult<Project> {
    let state = Arc::clone(&state);
    worker(move || {
        ensure!(
            studio::valid_id(&id),
            "Use a lowercase mod ID such as author.my-mod"
        );
        studio::create(
            &projects(&state).join(&id),
            Project::new(id, name, template),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn studio_read(
    state: AppState<'_>,
    id: String,
    file: String,
) -> UiResult<Document> {
    let state = Arc::clone(&state);
    worker(move || studio::document(&studio::project_path(&projects(&state), &id)?, &file)).await
}

#[tauri::command]
pub(super) async fn studio_save(
    state: AppState<'_>,
    id: String,
    file: String,
    text: String,
    revision: String,
) -> UiResult<Document> {
    let state = Arc::clone(&state);
    worker(move || {
        let _lock = state
            .studio
            .lock()
            .map_err(|_| anyhow::anyhow!("Could not open Mod Studio"))?;
        studio::save(
            &studio::project_path(&projects(&state), &id)?,
            &file,
            text,
            &revision,
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn studio_open(state: AppState<'_>, id: String) -> UiResult<()> {
    let state = Arc::clone(&state);
    worker(move || show_directory(&studio::project_path(&projects(&state), &id)?)).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Mode {
    Check,
    Build,
    Play,
    Export,
}

#[tauri::command]
pub(super) async fn studio_build(
    app: AppHandle,
    state: AppState<'_>,
    id: String,
    target: String,
    mode: Mode,
    destination: Option<PathBuf>,
) -> UiResult<Build> {
    let state = Arc::clone(&state);
    worker(move || {
        let _lock = state
            .studio
            .lock()
            .map_err(|_| anyhow::anyhow!("Could not open Mod Studio"))?;
        let path = studio::project_path(&projects(&state), &id)?;
        let target = Target::parse(&target)?;
        let install = if matches!(mode, Mode::Play) {
            ensure!(
                supports_isolation(),
                "Isolated test play is available on macOS and Linux"
            );
            ensure!(
                !matches!(state.status()?.phase, "running" | "starting"),
                "Close the running game before starting a test"
            );
            let (install, current_target) = game_target(&state)?;
            ensure!(
                target == current_target,
                "The installed game requires the {} target",
                current_target.0
            );
            Some(install)
        } else {
            None
        };
        let build = studio::build(&path, target, !matches!(mode, Mode::Check))?;
        if let Some(package) = &build.package {
            if matches!(mode, Mode::Export) {
                let destination = destination.context("Choose where to save the ZIP")?;
                ensure!(
                    destination
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip")),
                    "Use a .zip extension"
                );
                studio::export(&path, package, &destination)?;
            }
            if let Some(install) = install {
                let package = package.clone();
                begin_launch(app, Arc::clone(&state), move |state, app| {
                    state.run_logged(app, "studio_test", |log, ready| {
                        writeln!(log, "[Juniboot] Mod Studio test: {id}")?;
                        start(
                            &path.join(".juniboot/test"),
                            &install.path,
                            &package,
                            log,
                            ready,
                        )
                    })
                })?;
            }
        }
        Ok(build)
    })
    .await
}

fn start(
    profile: &Path,
    game: &Path,
    package: &Path,
    log: &mut std::fs::File,
    ready: Option<&Path>,
) -> Result<std::process::Child> {
    std::fs::create_dir_all(profile)?;
    let mut command = crate::launch::child_command(std::env::current_exe()?);
    command
        .arg("run")
        .arg("--game-dir")
        .arg(game)
        .arg("--mods-dir")
        .arg(package.parent().context("Missing mod package parent")?)
        .arg("--bake-cache")
        .arg(profile.join("builds"))
        .arg("--asset-cache")
        .arg(profile.join("texture-cache"))
        .arg("--control-settings")
        .arg(profile.join("mod-settings.json"))
        .arg("--profile-dir")
        .arg(profile.join("saves"))
        .arg("--report")
        .arg(profile.join("startup.json"))
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log.try_clone()?);
    if let Some(ready) = ready {
        command.env(crate::launch::READY_ENV, ready);
    }
    command.spawn().context("Starting the Mod Studio test game")
}
