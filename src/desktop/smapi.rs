use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};

use super::packages::unpack_zip;
use crate::{bake, launch};

#[cfg(windows)]
const EXECUTABLE: &str = "StardewModdingAPI.exe";
#[cfg(not(windows))]
const EXECUTABLE: &str = "StardewModdingAPI";
pub(super) const VERSION: &str = env!("JUNIBOOT_SMAPI_VERSION");
const PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/smapi.zip"));
const MARKER: &str = ".juniboot-smapi-build";
const GAME_DEPS: &str = "Stardew Valley.deps.json";
const SMAPI_DEPS: &str = "StardewModdingAPI.deps.json";

pub(crate) fn command(
    root: &Path,
    original: &Path,
    mods: &Path,
    log: &mut impl Write,
) -> Result<Command> {
    let game = prepare(root, original, log)?;
    let mut command = launch::child_command(game.join(EXECUTABLE));
    command
        .current_dir(game)
        .env("SMAPI_MODS_PATH", mods)
        .env_remove("SMAPI_NO_TERMINAL");
    Ok(command)
}

fn prepare(root: &Path, original: &Path, log: &mut impl Write) -> Result<PathBuf> {
    ensure!(
        !bake::is_baked(original) && !original.join(MARKER).exists(),
        "Choose the original Stardew Valley installation for this SMAPI profile"
    );
    let game_root = bake::game_root(original)?;
    let relative = original.strip_prefix(game_root)?;
    let files = bake::game_files(game_root, original, |name| {
        let name = name.to_ascii_lowercase();
        name.starts_with("stardewmoddingapi") || name == "unix-launcher.sh"
    })?;
    let fingerprint = || -> Result<String> {
        let mut hash = Sha256::new();
        hash.update(b"juniboot-smapi-v1");
        hash.update(Sha256::digest(PAYLOAD));
        hash.update(game_root.as_os_str().as_encoded_bytes());
        bake::fingerprint_files(&mut hash, game_root, &files)?;
        Ok(format!("{:x}", hash.finalize()))
    };
    let key = fingerprint()?;
    let bundle = !relative.as_os_str().is_empty();
    let name = if bundle {
        "Stardew Valley.app"
    } else {
        "Stardew Valley"
    };
    let destination =
        bake::destination_path(&root.join("smapi-builds").join(&key[..24]).join(name))?;
    ensure!(
        !destination.starts_with(game_root),
        "Choose a Juniboot data folder outside the game installation"
    );
    let game = destination.join(relative);
    if matches_build(&game, &key) {
        writeln!(log, "[Juniboot] Reusing the managed SMAPI {VERSION} build")?;
        return Ok(game);
    }
    ensure!(
        !destination.try_exists()?,
        "The managed SMAPI build is incomplete. Remove it and launch again: {}",
        destination.display()
    );

    writeln!(
        log,
        "[Juniboot] Preparing a local game copy with SMAPI {VERSION}…"
    )?;
    let parent = destination.parent().context("Missing SMAPI build parent")?;
    fs::create_dir_all(parent)?;
    let stage = tempfile::tempdir_in(parent)?;
    let snapshot = stage.path().join(name);
    bake::copy_files(game_root, &snapshot, &files)?;
    let staged_game = snapshot.join(relative);
    install_runtime(&staged_game)?;
    ensure!(
        fingerprint()? == key,
        "The Stardew Valley installation changed during the copy. Launch again."
    );
    fs::write(staged_game.join(MARKER), &key)?;
    if bundle && cfg!(target_os = "macos") {
        bake::sign_mac_bundle(&snapshot)?;
    }
    if let Err(error) = fs::rename(&snapshot, &destination)
        && !matches_build(&game, &key)
    {
        return Err(error).context("Publishing the managed SMAPI build");
    }
    Ok(game)
}

fn install_runtime(game: &Path) -> Result<()> {
    let has_steam_id = game.join("steam_appid.txt").is_file();
    unpack_zip(Cursor::new(PAYLOAD), game, |relative| {
        !relative.starts_with("Mods")
            && relative != Path::new("unix-launcher.sh")
            && !(has_steam_id && relative == Path::new("steam_appid.txt"))
    })
    .context("Installing the bundled SMAPI runtime in the local copy")?;
    fs::copy(game.join(GAME_DEPS), game.join(SMAPI_DEPS))
        .context("Preparing SMAPI's dependency manifest")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(game.join(EXECUTABLE), fs::Permissions::from_mode(0o755))?;
    }
    ensure!(has_runtime(game), "The bundled SMAPI runtime is incomplete");
    Ok(())
}

fn has_runtime(game: &Path) -> bool {
    [
        launch::GAME_EXE,
        "Stardew Valley.dll",
        EXECUTABLE,
        "StardewModdingAPI.dll",
        "StardewModdingAPI.runtimeconfig.json",
        SMAPI_DEPS,
        "smapi-internal/config.json",
    ]
    .iter()
    .all(|path| game.join(path).is_file())
}

fn matches_build(game: &Path, key: &str) -> bool {
    has_runtime(game) && fs::read_to_string(game.join(MARKER)).is_ok_and(|value| value == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepares_bundled_runtime_and_reuses_the_game_copy() -> Result<()> {
        let temporary = tempfile::tempdir()?;
        let root = temporary.path().join("data");
        let original = temporary.path().join("game");
        fs::create_dir(&original)?;
        fs::create_dir(original.join("smapi-internal"))?;
        fs::write(
            original.join("smapi-internal/old.txt"),
            "existing installation",
        )?;
        fs::write(original.join(launch::GAME_EXE), [])?;
        fs::write(original.join("Stardew Valley.dll"), "original game")?;
        fs::write(original.join(GAME_DEPS), "{}")?;
        fs::write(original.join(EXECUTABLE), "existing SMAPI")?;

        let mods = root.join("profile/mods");
        let mut log = Vec::new();
        let original = original.canonicalize()?;
        let launch = command(&root, &original, &mods, &mut log)?;
        let game = launch.get_current_dir().context("missing game directory")?;
        assert_eq!(launch.get_program(), game.join(EXECUTABLE));
        assert!(
            launch
                .get_envs()
                .any(|(key, value)| { key == crate::launch::NEXUS_API_KEY_ENV && value.is_none() })
        );
        assert!(
            launch.get_envs().any(|(key, value)| {
                key == "SMAPI_MODS_PATH" && value == Some(mods.as_os_str())
            })
        );
        assert_eq!(fs::read(game.join(SMAPI_DEPS))?, b"{}");
        assert_eq!(fs::read(game.join("Stardew Valley.dll"))?, b"original game");
        assert!(!game.join("smapi-internal/old.txt").exists());
        assert_eq!(fs::read(original.join(EXECUTABLE))?, b"existing SMAPI");
        assert!(!original.join(SMAPI_DEPS).exists());

        assert_eq!(prepare(&root, &original, &mut log)?, game);
        assert!(String::from_utf8(log)?.contains("Reusing the managed SMAPI"));
        Ok(())
    }
}
