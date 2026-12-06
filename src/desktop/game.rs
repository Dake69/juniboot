use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};

use anyhow::{Context, Result};
use serde::Serialize;

use super::catalog::{Catalog, Profile, Runtime};

const STARDEW_APP_ID: u32 = 413150;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Install {
    pub(super) path: PathBuf,
}

pub fn inspect(path: &Path) -> Result<Install> {
    let path = crate::launch::game_directory(path)
        .context("This folder does not contain the Stardew Valley game files")?;
    Ok(Install { path })
}

pub fn detect() -> Result<Install> {
    let standard = standard_steam_dirs()
        .into_iter()
        .filter_map(|path| steamlocate::SteamDir::from_dir(&path).ok());
    if let Some(install) = steamlocate::locate_all()
        .unwrap_or_default()
        .into_iter()
        .chain(standard)
        .find_map(|steam| steam_install(&steam))
    {
        return Ok(install);
    }

    let mut standalone = Vec::new();
    if let Some(home) = std::env::home_dir() {
        if cfg!(target_os = "macos") {
            standalone.push(home.join("Applications/Stardew Valley.app"));
            standalone.push(PathBuf::from("/Applications/Stardew Valley.app"));
        } else if cfg!(target_os = "linux") {
            standalone.push(home.join("GOG Games/Stardew Valley/game"));
        }
    }
    standalone.into_iter().find_map(|path| inspect(&path).ok()).context(
        "Stardew Valley was not found in Steam libraries. If you installed it elsewhere, choose the game folder.",
    )
}

fn standard_steam_dirs() -> Vec<PathBuf> {
    if cfg!(windows) {
        return ["ProgramFiles(x86)", "ProgramFiles"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(|path| PathBuf::from(path).join("Steam"))
            .collect();
    }
    if cfg!(target_os = "linux") {
        return std::env::home_dir()
            .map(|home| home.join(".local/share/Steam"))
            .into_iter()
            .collect();
    }
    Vec::new()
}

fn steam_install(steam: &steamlocate::SteamDir) -> Option<Install> {
    steam_library_install(steam.path()).or_else(|| {
        steam
            .library_paths()
            .ok()?
            .iter()
            .filter(|path| *path != steam.path())
            .find_map(|path| steam_library_install(path))
    })
}

fn steam_library_install(path: &Path) -> Option<Install> {
    for name in ["steamapps", "SteamApps"] {
        if let Ok(install) = inspect(&path.join(name).join("common/Stardew Valley")) {
            return Some(install);
        }
    }
    let library = steamlocate::Library::from_dir(path).ok()?;
    let app = library.app(STARDEW_APP_ID)?.ok()?;
    let folder = Path::new(&app.install_dir);
    if app.app_id != STARDEW_APP_ID
        || folder.file_name().is_none()
        || folder.components().count() != 1
    {
        return None;
    }
    inspect(&library.resolve_app_dir(&app)).ok()
}

pub(super) fn installed(catalog: &Catalog) -> Result<Install> {
    match catalog
        .game_dir
        .as_deref()
        .and_then(|path| inspect(path).ok())
    {
        Some(install) => Ok(install),
        None => detect(),
    }
}

pub fn start(
    root: &Path,
    catalog: &Catalog,
    profile: Option<&Profile>,
    log: &mut File,
    ready: Option<&Path>,
) -> Result<Child> {
    let install = installed(catalog)?;
    let mut command = if profile.is_some_and(|profile| profile.runtime == Runtime::Smapi) {
        let profile = profile.context("Select a modpack")?;
        let active = super::packages::stage_profile(root, catalog, profile)?;
        let mut command = super::smapi::command(root, &install.path, &active, log)?;
        if profile.isolated {
            crate::launch::isolate_profile(
                &mut command,
                &root
                    .join("profiles")
                    .join(profile.key.to_string())
                    .join("saves"),
            )?;
        }
        command
    } else {
        let mut command = crate::launch::child_command(std::env::current_exe()?);
        command
            .arg("run")
            .arg("--game-dir")
            .arg(install.path)
            .env("JUNIBOOT_FARM_SCENES", super::farm_scene::root(root));
        if let Some(profile) = profile {
            let profile_root = root.join("profiles").join(profile.key.to_string());
            let active = super::packages::stage_profile(root, catalog, profile)?;
            command
                .arg("--mods-dir")
                .arg(active)
                .arg("--bake-cache")
                .arg(profile_root.join("builds"))
                .arg("--asset-cache")
                .arg(profile_root.join("texture-cache"))
                .arg("--control-settings")
                .arg(profile_root.join("mod-settings.json"))
                .arg("--report")
                .arg(root.join("logs/latest-startup.json"));
            if profile.runtime == Runtime::Compatible {
                command.arg("--compatible-mods");
            }
            if profile.isolated {
                command.arg("--profile-dir").arg(profile_root.join("saves"));
            }
        } else {
            command.arg("--vanilla");
        }
        if let Some(ready) = ready {
            command.env(crate::launch::READY_ENV, ready);
        }
        command
    };
    writeln!(
        log,
        "[Juniboot] Profile: {}",
        profile.map_or("Vanilla", |profile| &profile.name)
    )?;
    command
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log.try_clone()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    command.spawn().context("Launching Stardew Valley")
}

pub(super) fn start_farm_scene(
    root: &Path,
    catalog: &Catalog,
    summary: &super::farm_profile::Summary,
    saves: &Path,
    slot: &str,
    log: &mut File,
    ready: Option<&Path>,
) -> Result<Child> {
    let install = installed(catalog)?;
    let base = saves.parent().context("Missing farm preview directory")?;
    let profiles = root.join("profiles");
    let isolated = catalog.profiles.iter().find(|profile| {
        summary
            .save_folder
            .starts_with(profiles.join(profile.key.to_string()).join("saves"))
    });
    let matched = isolated.or_else(|| {
        if summary.save_folder.starts_with(&profiles) {
            return None;
        }
        catalog
            .active
            .and_then(|key| catalog.profile(key).ok())
            .filter(|profile| !profile.isolated)
    });
    let mut command = crate::launch::child_command(std::env::current_exe()?);
    command.arg("run");
    let mods = if let Some(profile) = matched {
        if profile.runtime != Runtime::Juniboot {
            command.arg("--compatible-mods");
        }
        super::packages::stage_profile(root, catalog, profile)?
    } else {
        let empty = base.join("mods");
        std::fs::create_dir_all(&empty)?;
        empty
    };
    command
        .arg("--game-dir")
        .arg(install.path)
        .arg("--mods-dir")
        .arg(mods)
        .arg("--bake-cache")
        .arg(root.join("farm-preview-builds"))
        .env("JUNIBOOT_FARM_SCENES", super::farm_scene::root(root))
        .env("JUNIBOOT_FARM_RENDER_SAVES", saves)
        .env("JUNIBOOT_FARM_RENDER_SLOT", slot)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log.try_clone()?);
    if super::supports_isolation() {
        command.arg("--profile-dir").arg(base.join("profile"));
    }
    if let Some(ready) = ready {
        command.env(crate::launch::READY_ENV, ready);
    }
    writeln!(
        log,
        "[Juniboot] Rendering a disposable copy of the selected farm."
    )?;
    command
        .spawn()
        .context("Starting Stardew Valley to render the farm profile")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn game_files(path: &Path) {
        fs::create_dir_all(path).unwrap();
        let exe = if cfg!(windows) {
            "Stardew Valley.exe"
        } else {
            "Stardew Valley"
        };
        for name in [
            exe,
            "Stardew Valley.dll",
            "Stardew Valley.runtimeconfig.json",
        ] {
            fs::write(path.join(name), []).unwrap();
        }
    }

    #[test]
    fn finds_standard_steam_install_without_library_metadata() {
        let temporary = tempfile::tempdir().unwrap();
        let game = temporary.path().join("steamapps/common/Stardew Valley");
        game_files(&game);
        let steam = steamlocate::SteamDir::from_dir(temporary.path()).unwrap();

        assert_eq!(
            steam_install(&steam).unwrap().path,
            game.canonicalize().unwrap()
        );
    }

    #[test]
    fn finds_app_id_in_another_library_and_resolves_nested_mac_bundle() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().canonicalize().unwrap();
        let steam_path = root.join("Steam");
        let library = root.join("Other Library");
        let game = library.join("steamapps/common/Farm/Stardew Valley.app/Contents/MacOS");
        game_files(&game);
        let incomplete = steam_path.join("steamapps/common/Stardew Valley");
        fs::create_dir_all(&incomplete).unwrap();
        fs::write(incomplete.join("Stardew Valley.dll"), []).unwrap();
        let library_path = library.to_str().unwrap().replace('\\', "\\\\");
        fs::write(
            steam_path.join("steamapps/libraryfolders.vdf"),
            format!(r#""libraryfolders" {{ "1" {{ "path" "{library_path}" }} }}"#),
        )
        .unwrap();
        fs::write(
            library.join("steamapps/appmanifest_413150.acf"),
            r#""AppState" { "appid" "413150" "installdir" "Farm" }"#,
        )
        .unwrap();
        let steam = steamlocate::SteamDir::from_dir(&steam_path).unwrap();

        assert_eq!(steam_install(&steam).unwrap().path, game);
    }
}
