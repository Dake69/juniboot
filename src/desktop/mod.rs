mod catalog;
mod game;
mod nexus;
mod packages;
mod reporting;
pub(crate) mod smapi;
mod studio;
mod support;

use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

use catalog::{Catalog, EditProfile};

struct Workspace {
    root: PathBuf,
    catalog: Mutex<Catalog>,
    status: Mutex<LaunchStatus>,
    studio: Mutex<()>,
    nexus: Mutex<Option<(nexus::Nexus, nexus::Account)>>,
    nexus_pending: Mutex<Option<(nexus::ManagerFile, String)>>,
    mock: support::MockEndpoints,
}

type AppState<'a> = State<'a, Arc<Workspace>>;
type UiResult<T> = Result<T, String>;

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct LaunchStatus {
    phase: &'static str,
    message: String,
    code: Option<i32>,
    game_closed: bool,
}

impl LaunchStatus {
    fn notify(&self, app: &AppHandle) {
        let _ = app.emit("launch-status", self);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    catalog: Catalog,
    install: Option<game::Install>,
    data_dir: PathBuf,
    isolation_supported: bool,
    patreon_available: bool,
    remote_support_available: bool,
}

#[derive(Serialize)]
struct ImportResult {
    added: usize,
    profile: Option<catalog::Profile>,
}

fn supports_isolation() -> bool {
    cfg!(any(target_os = "macos", target_os = "linux"))
}

impl Workspace {
    fn new(root: PathBuf) -> Result<Self> {
        let catalog = Catalog::load(&root)?;
        let root = root.canonicalize()?;
        Ok(Self {
            mock: support::MockEndpoints::new(&root),
            root,
            catalog: Mutex::new(catalog),
            status: Mutex::new(LaunchStatus {
                phase: "idle",
                ..LaunchStatus::default()
            }),
            studio: Mutex::new(()),
            nexus: Mutex::new(None),
            nexus_pending: Mutex::new(None),
        })
    }

    fn catalog(&self) -> Result<MutexGuard<'_, Catalog>> {
        self.catalog
            .lock()
            .map_err(|_| anyhow::anyhow!("Could not open the catalog"))
    }

    fn status(&self) -> Result<MutexGuard<'_, LaunchStatus>> {
        self.status
            .lock()
            .map_err(|_| anyhow::anyhow!("Could not read the launch status"))
    }

    fn nexus(&self) -> Result<MutexGuard<'_, Option<(nexus::Nexus, nexus::Account)>>> {
        self.nexus
            .lock()
            .map_err(|_| anyhow::anyhow!("Could not open the Nexus Mods session"))
    }

    fn nexus_client(&self) -> Result<nexus::Nexus> {
        self.nexus()?
            .as_ref()
            .map(|(client, _)| client.clone())
            .context("Connect your Nexus Mods account with a personal API key")
    }

    fn edit<T>(&self, apply: impl FnOnce(&mut Catalog) -> Result<T>) -> Result<T> {
        let mut current = self.catalog()?;
        let mut next = current.clone();
        let value = apply(&mut next)?;
        next.write(&self.root)?;
        *current = next;
        Ok(value)
    }

    fn log_path(&self) -> PathBuf {
        self.root.join("logs").join("latest.log")
    }

    fn import(&self, source: packages::ImportSource, as_pack: bool) -> Result<ImportResult> {
        let mut current = self.catalog()?;
        let mut catalog = current.clone();
        let (added, profile) = source.install(&self.root, &mut catalog, as_pack)?;
        *current = catalog;
        Ok(ImportResult { added, profile })
    }

    fn run_game(&self, catalog: &Catalog, app: &AppHandle) -> Result<i32> {
        let profile = catalog.active.map(|key| catalog.profile(key)).transpose()?;
        let wait_for_ready =
            profile.is_none_or(|profile| profile.runtime != catalog::Runtime::Smapi);
        self.run_logged(app, wait_for_ready, |log, ready| {
            game::start(&self.root, catalog, profile, log, ready)
        })
    }

    fn run_logged(
        &self,
        app: &AppHandle,
        wait_for_ready: bool,
        spawn: impl FnOnce(&mut fs::File, Option<&Path>) -> Result<std::process::Child>,
    ) -> Result<i32> {
        let log_path = self.log_path();
        fs::create_dir_all(log_path.parent().context("Missing log folder")?)?;
        let mut log = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(log_path)?;
        let result = (|| -> Result<i32> {
            let ready_dir = wait_for_ready
                .then(|| tempfile::tempdir_in(&self.root))
                .transpose()?;
            let ready = ready_dir
                .as_ref()
                .map(|directory| directory.path().join("ready"));
            let mut child = spawn(&mut log, ready.as_deref())?;
            let status = loop {
                if ready.as_ref().is_none_or(|path| path.is_file()) {
                    let running = {
                        let mut status = self.status()?;
                        status.phase = "running";
                        status.clone()
                    };
                    self.mock.record("game_started", json!({}));
                    running.notify(app);
                    break child.wait().context("Waiting for the game to exit")?;
                }
                if let Some(status) = child
                    .try_wait()
                    .context("Checking whether the game started")?
                {
                    break status;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            };
            let code = status.code().unwrap_or(1);
            writeln!(log, "\n[Juniboot] Exit code: {code}")?;
            Ok(code)
        })();
        if let Err(error) = &result {
            let _ = writeln!(log, "[Juniboot] Launch failed: {error:#}");
        }
        result
    }
}

fn ui<T>(result: Result<T>) -> UiResult<T> {
    result.map_err(|error| format!("{error:#}"))
}

async fn worker<T: Send + 'static>(
    task: impl FnOnce() -> Result<T> + Send + 'static,
) -> UiResult<T> {
    tauri::async_runtime::spawn_blocking(move || ui(task()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn snapshot(state: AppState<'_>) -> UiResult<Snapshot> {
    let state = Arc::clone(&state);
    worker(move || {
        let mut current = state.catalog()?;
        let install = current
            .game_dir
            .as_deref()
            .and_then(|path| game::inspect(path).ok())
            .or_else(|| game::detect().ok());
        if let Some(install) = &install
            && current.game_dir.as_deref() != Some(&install.path)
        {
            let mut next = current.clone();
            next.game_dir = Some(install.path.clone());
            next.write(&state.root)?;
            *current = next;
        }
        let patreon_available = match support::patreon_url(&state.root) {
            Ok(Some(_)) => true,
            Ok(None) => false,
            Err(_) => {
                state
                    .mock
                    .record("launcher_error", json!({"source": "support_config"}));
                false
            }
        };
        Ok(Snapshot {
            catalog: current.clone(),
            install,
            data_dir: state.root.clone(),
            isolation_supported: supports_isolation(),
            patreon_available,
            remote_support_available: state.mock.remote_support_available(),
        })
    })
    .await
}

#[tauri::command]
async fn choose_path(
    app: AppHandle,
    kind: String,
    name: Option<String>,
) -> UiResult<Option<PathBuf>> {
    worker(move || {
        let picker = app.dialog().file();
        let selection = match kind.as_str() {
            "folder" => picker.set_title("Choose a folder").blocking_pick_folder(),
            "zip" | "pack" => picker
                .set_title(if kind == "pack" {
                    "Import a modpack archive"
                } else {
                    "Import a mod archive"
                })
                .add_filter("Mod archives", &["zip", "7z"])
                .blocking_pick_file(),
            "export" => picker
                .set_title("Export modpack")
                .add_filter("ZIP", &["zip"])
                .set_file_name(name.as_deref().unwrap_or("Juniboot.zip"))
                .blocking_save_file(),
            "nexus" => picker
                .set_title("Save Nexus Mods file")
                .set_file_name(name.as_deref().unwrap_or("Nexus download"))
                .blocking_save_file(),
            _ => anyhow::bail!("Unknown file picker type"),
        };
        let path = selection.map(|file| file.into_path()).transpose()?;
        Ok(path.map(|path| {
            if kind == "export"
                && !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
            {
                let mut name = path.into_os_string();
                name.push(".zip");
                PathBuf::from(name)
            } else {
                path
            }
        }))
    })
    .await
}

#[tauri::command]
async fn save_install(state: AppState<'_>, path: Option<PathBuf>) -> UiResult<()> {
    let state = Arc::clone(&state);
    worker(move || {
        let path = match path {
            Some(path) => crate::launch::game_directory(&path)
                .context("Choose your Stardew Valley installation folder")?,
            None => game::detect()?.path,
        };
        state.edit(|catalog| {
            catalog.game_dir = Some(path);
            Ok(())
        })
    })
    .await
}

#[tauri::command]
async fn save_profile(state: AppState<'_>, input: EditProfile) -> UiResult<catalog::Profile> {
    let state = Arc::clone(&state);
    worker(move || {
        state.edit(|catalog| {
            let create = input.key.is_none();
            let profile = catalog.save_profile(input)?;
            if create {
                catalog.active = Some(profile.key);
            }
            Ok(profile)
        })
    })
    .await
}

#[tauri::command]
async fn select_profile(state: AppState<'_>, key: Option<Uuid>) -> UiResult<()> {
    let state = Arc::clone(&state);
    worker(move || {
        state.edit(|catalog| {
            if let Some(key) = key {
                catalog.profile(key)?;
            }
            catalog.active = key;
            Ok(())
        })
    })
    .await
}

#[tauri::command]
async fn remove_profile(state: AppState<'_>, key: Uuid) -> UiResult<()> {
    let state = Arc::clone(&state);
    worker(move || {
        state.edit(|catalog| {
            catalog.profiles.retain(|profile| profile.key != key);
            if catalog.active == Some(key) {
                catalog.active = catalog.profiles.first().map(|profile| profile.key);
            }
            Ok(())
        })
    })
    .await
}

#[tauri::command]
async fn remove_mod(state: AppState<'_>, key: Uuid) -> UiResult<()> {
    let state = Arc::clone(&state);
    worker(move || {
        state.edit(|catalog| {
            catalog.mods.retain(|item| item.key != key);
            for profile in &mut catalog.profiles {
                profile.enabled.retain(|item| *item != key);
            }
            Ok(())
        })
    })
    .await
}

#[tauri::command]
async fn import_package(
    state: AppState<'_>,
    path: PathBuf,
    as_pack: bool,
) -> UiResult<ImportResult> {
    let state = Arc::clone(&state);
    worker(move || state.import(packages::ImportSource::read(&path)?, as_pack)).await
}

#[tauri::command]
async fn import_nexus(
    app: AppHandle,
    state: AppState<'_>,
    link: String,
    api_key: Option<String>,
    collection_only: Option<bool>,
) -> UiResult<NexusDownload> {
    let state = Arc::clone(&state);
    worker(move || {
        let client = match api_key {
            Some(key) => nexus::Nexus::with_credentials(Some(key))?,
            None => state
                .nexus_client()
                .or_else(|_| nexus::Nexus::with_credentials(None))?,
        };
        let source = nexus::import(
            &link,
            &client,
            collection_only.unwrap_or(false),
            |current, total| {
                let _ = app.emit("nexus-progress", [current, total]);
            },
        )?;
        match source {
            nexus::LinkImport::Ready(source) => Ok(NexusDownload::Imported {
                result: state.import(source, false)?,
            }),
            nexus::LinkImport::NeedsApproval(file) => Ok(NexusDownload::NeedsApproval { file }),
        }
    })
    .await
}

#[tauri::command]
async fn nexus_search(
    state: AppState<'_>,
    query: String,
    sort: nexus::BrowseSort,
    cursor: Option<String>,
) -> UiResult<nexus::BrowsePage> {
    let state = Arc::clone(&state);
    worker(move || {
        let client = state.nexus()?.as_ref().map(|(client, _)| client.clone());
        nexus::search(client.as_ref(), &query, sort, cursor.as_deref())
    })
    .await
}

#[tauri::command]
async fn nexus_status(state: AppState<'_>) -> UiResult<Option<nexus::Account>> {
    ui(state
        .nexus()
        .map(|connection| connection.as_ref().map(|(_, account)| account.clone())))
}

#[tauri::command]
async fn nexus_connect(state: AppState<'_>, api_key: String) -> UiResult<nexus::Account> {
    let state = Arc::clone(&state);
    worker(move || {
        let (client, account) = nexus::Nexus::connect(Some(api_key))?;
        *state.nexus()? = Some((client, account.clone()));
        Ok(account)
    })
    .await
}

#[tauri::command]
async fn nexus_disconnect(state: AppState<'_>) -> UiResult<()> {
    ui(state.nexus().map(|mut connection| *connection = None))
}

#[tauri::command]
async fn nexus_files(state: AppState<'_>, mod_id: u32) -> UiResult<nexus::DownloadChoices> {
    let state = Arc::clone(&state);
    worker(move || state.nexus_client()?.files(mod_id)).await
}

#[tauri::command]
async fn nexus_updates(state: AppState<'_>) -> UiResult<nexus::UpdateReport> {
    let state = Arc::clone(&state);
    worker(move || {
        let installed = state.catalog()?.clone();
        let client = state.nexus_client().ok();
        nexus::check_updates(&state.root, &installed, client.as_ref())
    })
    .await
}

#[tauri::command]
async fn nexus_update_choice(state: AppState<'_>, key: Uuid) -> UiResult<Option<u32>> {
    let state = Arc::clone(&state);
    worker(move || {
        let item = state
            .catalog()?
            .mods
            .iter()
            .find(|item| item.key == key)
            .cloned()
            .context("The installed mod was removed")?;
        let source = packages::installed_nexus(&state.root, &item)
            .context("This mod has no linked Nexus Mods source")?;
        state.nexus_client()?.update_file(&source, &item.version)
    })
    .await
}

#[tauri::command]
fn nexus_pending(state: AppState<'_>) -> UiResult<Option<nexus::ManagerFile>> {
    state
        .nexus_pending
        .lock()
        .map(|pending| pending.as_ref().map(|(file, _)| file.clone()))
        .map_err(|_| "Could not read the Nexus download link".into())
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum NexusDownload {
    Imported { result: ImportResult },
    Saved,
    NeedsApproval { file: nexus::ManagerFile },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NexusUpdateTarget {
    key: Uuid,
    profile: Option<Uuid>,
}

#[tauri::command]
async fn nexus_download(
    app: AppHandle,
    state: AppState<'_>,
    mod_id: u32,
    file_id: u32,
    manager_link: Option<String>,
    destination: Option<PathBuf>,
    update: Option<NexusUpdateTarget>,
) -> UiResult<NexusDownload> {
    let state = Arc::clone(&state);
    worker(move || {
        let client = state.nexus_client()?;
        let updating = update
            .map(|target| -> Result<_> {
                ensure!(
                    destination.is_none(),
                    "Updates are imported into the library"
                );
                let old = state
                    .catalog()?
                    .mods
                    .iter()
                    .find(|item| item.key == target.key)
                    .cloned()
                    .context("The installed mod was removed")?;
                let source = packages::installed_nexus(&state.root, &old)
                    .context("This mod has no linked Nexus Mods source")?;
                ensure!(
                    source.mod_id == mod_id
                        && client.update_file(&source, &old.version)? == Some(file_id),
                    "The recommended update changed. Check for updates again."
                );
                Ok((target, source))
            })
            .transpose()?;
        let received = state.nexus_pending.lock().ok().and_then(|pending| {
            pending
                .as_ref()
                .filter(|(file, _)| file.mod_id == mod_id && file.file_id == file_id)
                .map(|(_, link)| link.clone())
        });
        let result = client.download_file(
            mod_id,
            file_id,
            manager_link.as_deref().or(received.as_deref()),
            destination.as_deref(),
            |received, total| {
                let _ = app.emit("nexus-file-progress", (mod_id, file_id, received, total));
            },
        );
        if result.is_ok()
            && let Some(received) = &received
            && let Ok(mut pending) = state.nexus_pending.lock()
            && pending.as_ref().is_some_and(|(_, link)| link == received)
        {
            *pending = None;
        }
        match result {
            Ok(Some(source)) => {
                let result = if let Some((target, expected)) = updating {
                    let mut current = state.catalog()?;
                    let mut next = current.clone();
                    let (added, profile) =
                        source.install_with(&state.root, &mut next, false, |catalog, keys| {
                            packages::apply_nexus_update(
                                &state.root,
                                catalog,
                                keys,
                                target.key,
                                target.profile,
                                &expected,
                            )
                        })?;
                    *current = next;
                    ImportResult { added, profile }
                } else {
                    state.import(source, false)?
                };
                Ok(NexusDownload::Imported { result })
            }
            Ok(None) => Ok(NexusDownload::Saved),
            Err(error) if error.is::<nexus::DownloadApproval>() => {
                Ok(NexusDownload::NeedsApproval {
                    file: nexus::ManagerFile { mod_id, file_id },
                })
            }
            Err(error) => Err(error),
        }
    })
    .await
}

#[tauri::command]
async fn nexus_open(section: String, mod_id: Option<u32>, file_id: Option<u32>) -> UiResult<()> {
    worker(move || {
        let url = match (section.as_str(), mod_id, file_id) {
            ("key", None, None) => "https://www.nexusmods.com/users/myaccount?tab=api".to_owned(),
            ("catalog", None, None) => {
                "https://www.nexusmods.com/games/stardewvalley/mods".to_owned()
            }
            ("collections", None, None) => {
                "https://www.nexusmods.com/games/stardewvalley/collections".to_owned()
            }
            ("mod", Some(id), None) if id > 0 => {
                format!("https://www.nexusmods.com/stardewvalley/mods/{id}?tab=files")
            }
            ("file", Some(id), Some(file)) if id > 0 && file > 0 => format!(
                "https://www.nexusmods.com/stardewvalley/mods/{id}?tab=files&file_id={file}"
            ),
            _ => anyhow::bail!("Unknown Nexus Mods page"),
        };
        show_directory(Path::new(&url)).context("Opening Nexus Mods in the browser")
    })
    .await
}

#[tauri::command]
async fn export_profile(state: AppState<'_>, key: Uuid, path: PathBuf) -> UiResult<()> {
    let state = Arc::clone(&state);
    worker(move || {
        let catalog = state.catalog()?.clone();
        packages::export(&state.root, &catalog, catalog.profile(key)?, &path)
    })
    .await
}

#[tauri::command]
fn play(app: AppHandle, state: AppState<'_>) -> UiResult<()> {
    ui((|| {
        let catalog = state.catalog()?.clone();
        begin_launch(app, Arc::clone(&state), move |state, app| {
            state.run_game(&catalog, app)
        })
    })())
}

fn begin_launch(
    app: AppHandle,
    state: Arc<Workspace>,
    launch: impl FnOnce(&Workspace, &AppHandle) -> Result<i32> + Send + 'static,
) -> Result<()> {
    let starting = {
        let mut status = state.status()?;
        ensure!(
            !matches!(status.phase, "starting" | "running"),
            "The game is starting or already running"
        );
        *status = LaunchStatus {
            phase: "starting",
            ..LaunchStatus::default()
        };
        status.clone()
    };
    state.mock.record("game_launch_requested", json!({}));
    starting.notify(&app);
    std::thread::spawn(move || {
        let result = launch(&state, &app);
        let game_closed = state.status().is_ok_and(|status| status.phase == "running");
        let finished = match result {
            Ok(0) => LaunchStatus {
                phase: "finished",
                message: "Game closed".to_owned(),
                code: Some(0),
                game_closed,
            },
            Ok(code) => LaunchStatus {
                phase: "error",
                message: format!("The game exited with code {code}. Open the log for details."),
                code: Some(code),
                game_closed,
            },
            Err(error) => LaunchStatus {
                phase: "error",
                message: format!("{error:#}"),
                code: None,
                game_closed,
            },
        };
        if game_closed {
            state
                .mock
                .record("game_exited", json!({"exitCode": finished.code}));
        }
        if finished.phase == "error" {
            let event = if game_closed {
                "game_error"
            } else {
                "game_launch_failed"
            };
            state.mock.record(event, json!({"exitCode": finished.code}));
        }
        if let Ok(mut status) = state.status() {
            *status = finished.clone();
        }
        finished.notify(&app);
        if game_closed
            && let Some(window) = app.get_webview_window("main")
            && window.is_visible().is_ok_and(|visible| !visible)
        {
            let _ = window.show();
        }
    });
    Ok(())
}

#[tauri::command]
fn launch_status(state: AppState<'_>) -> UiResult<LaunchStatus> {
    ui(state.status().map(|status| status.clone()))
}

#[tauri::command]
async fn mock_log_event(state: AppState<'_>, input: support::UiEvent) -> UiResult<()> {
    let state = Arc::clone(&state);
    worker(move || state.mock.ui_event(input)).await
}

#[tauri::command]
async fn mock_submit_support(
    state: AppState<'_>,
    input: support::Ticket,
) -> UiResult<support::TicketReceipt> {
    let state = Arc::clone(&state);
    worker(move || state.mock.submit(input)).await
}

#[tauri::command]
async fn open_patreon(state: AppState<'_>) -> UiResult<()> {
    let state = Arc::clone(&state);
    worker(move || {
        let url =
            support::patreon_url(&state.root)?.context("The Patreon page is not configured")?;
        show_directory(Path::new(url.as_str())).context("Opening Patreon in the browser")?;
        state.mock.record("patreon_opened", json!({}));
        Ok(())
    })
    .await
}

#[tauri::command]
fn set_appearance(window: tauri::WebviewWindow, theme: Option<tauri::Theme>) -> UiResult<()> {
    window.set_theme(theme).map_err(|error| error.to_string())
}

#[tauri::command]
async fn read_log(state: AppState<'_>) -> UiResult<String> {
    let state = Arc::clone(&state);
    worker(move || {
        const TAIL: u64 = 192 * 1024;
        let mut file = match fs::File::open(state.log_path()) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
            Err(error) => return Err(error.into()),
        };
        let offset = file.metadata()?.len().saturating_sub(TAIL);
        file.seek(SeekFrom::Start(offset))?;
        let mut bytes = Vec::new();
        file.take(TAIL).read_to_end(&mut bytes)?;
        let body = String::from_utf8_lossy(&bytes);
        Ok(if offset == 0 {
            body.into_owned()
        } else {
            format!("…\n{body}")
        })
    })
    .await
}

#[tauri::command]
async fn open_directory(state: AppState<'_>, target: String) -> UiResult<()> {
    let state = Arc::clone(&state);
    worker(move || {
        let path = match target.as_str() {
            "data" => state.root.clone(),
            "logs" => state.root.join("logs"),
            "game" => state
                .catalog()?
                .game_dir
                .clone()
                .context("Choose the game folder")?,
            _ => anyhow::bail!("Unknown folder"),
        };
        fs::create_dir_all(&path)?;
        show_directory(&path)
    })
    .await
}

fn show_directory(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    const OPENER: &str = "open";
    #[cfg(windows)]
    const OPENER: &str = "explorer.exe";
    #[cfg(not(any(target_os = "macos", windows)))]
    const OPENER: &str = "xdg-open";
    crate::launch::child_command(OPENER)
        .arg(path)
        .spawn()
        .context("Opening the folder")?;
    Ok(())
}

pub fn run() -> Result<()> {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(state) = app.try_state::<Arc<Workspace>>() {
                state.mock.record("launcher_reopened", json!({}));
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
                let _ = window.emit("support-reminder", ());
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && let Some(state) = window.try_state::<Arc<Workspace>>()
                && state
                    .status()
                    .is_ok_and(|status| matches!(status.phase, "starting" | "running"))
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            let root = match std::env::var_os("JUNIBOOT_DATA_DIR") {
                Some(path) => PathBuf::from(path),
                None => app.path().app_data_dir()?,
            };
            let workspace = Workspace::new(root)?;
            workspace.mock.record("launcher_started", json!({}));
            app.manage(Arc::new(workspace));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            choose_path,
            save_install,
            save_profile,
            select_profile,
            remove_profile,
            remove_mod,
            import_package,
            import_nexus,
            nexus_search,
            nexus_status,
            nexus_connect,
            nexus_disconnect,
            nexus_files,
            nexus_updates,
            nexus_update_choice,
            nexus_pending,
            nexus_download,
            nexus_open,
            export_profile,
            play,
            launch_status,
            mock_log_event,
            mock_submit_support,
            open_patreon,
            set_appearance,
            read_log,
            open_directory,
            studio::studio_catalog,
            studio::studio_create,
            studio::studio_read,
            studio::studio_save,
            studio::studio_open,
            studio::studio_build
        ])
        .build(tauri::generate_context!())
        .context("Could not open the launcher")?;
    app.run(|_app, _event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = &_event
            && let Some(state) = _app.try_state::<Arc<Workspace>>()
            && let Some((file, url)) = urls.iter().rev().find_map(|url| {
                nexus::manager_file(url.as_str()).map(|file| (file, url.as_str().to_owned()))
            })
            && let Ok(mut pending) = state.nexus_pending.lock()
        {
            *pending = Some((file, url));
            drop(pending);
            let _ = _app.emit("nexus-link-ready", ());
            if let Some(window) = _app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
        #[cfg(target_os = "macos")]
        if matches!(
            _event,
            tauri::RunEvent::Reopen {
                has_visible_windows: false,
                ..
            }
        ) && let Some(window) = _app.get_webview_window("main")
        {
            let _ = window.show();
            let _ = window.set_focus();
        }
    });
    Ok(())
}
