use std::env;
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::Path;
use std::process::Command;

use sha2::{Digest, Sha256};

const VERSION: &str = "4.5.2";
const INSTALLER_SHA256: &str = "dd01ddca7b566bfe0d3b3d2d03833496abc56c53da976241f2ab443f5484acc4";

pub fn prepare(output: &Path) -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=smapi/build.rs");
    println!("cargo:rerun-if-env-changed=JUNIBOOT_SMAPI_ARCHIVE");
    println!("cargo:rustc-env=JUNIBOOT_SMAPI_VERSION={VERSION}");
    let target = env::var("CARGO_CFG_TARGET_OS")?;
    let (platform, payload_sha256) = match target.as_str() {
        "linux" => (
            "linux",
            "4dad351e50661038060eff7402a3c2a6d7af8e0f58c89afbeeaa9e8a282b8e88",
        ),
        "macos" => (
            "macOS",
            "ac9eabe67cf396365293361daa40f3e12d262492efa220a7d9310ddb4a5e34af",
        ),
        "windows" => (
            "windows",
            "9ec83773852e77bd33aa58feedb42c0eff0c8d317001691dea01767723784d2f",
        ),
        _ => return Err(format!("no bundled SMAPI runtime for {target}").into()),
    };
    let payload = output.join("smapi.zip");
    if matches_hash(&payload, payload_sha256) {
        return Ok(());
    }

    let download = output.join("smapi-installer.download");
    let archive_path = if let Some(local) = env::var_os("JUNIBOOT_SMAPI_ARCHIVE") {
        let local = std::path::PathBuf::from(local).canonicalize()?;
        println!("cargo:rerun-if-changed={}", local.display());
        local
    } else {
        let url = format!(
            "https://github.com/Pathoschild/SMAPI/releases/download/{VERSION}/SMAPI-{VERSION}-installer.zip"
        );
        let status = Command::new("curl")
            .args([
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--retry",
                "2",
            ])
            .args(["--max-time", "180", "--max-filesize", "45000000"])
            .arg("--output")
            .arg(&download)
            .arg(url)
            .status()?;
        if !status.success() {
            return Err("SMAPI download failed. Set JUNIBOOT_SMAPI_ARCHIVE to the official installer ZIP to build offline.".into());
        }
        download.clone()
    };
    if !matches_hash(&archive_path, INSTALLER_SHA256) {
        return Err("The SMAPI installer ZIP does not match the pinned SHA-256.".into());
    }
    let mut archive = zip::ZipArchive::new(BufReader::new(File::open(&archive_path)?))?;
    let mut platform_zip = archive.by_name(&format!(
        "SMAPI {VERSION} installer/internal/{platform}/install.dat"
    ))?;
    let temporary = output.join("smapi-payload.tmp");
    io::copy(&mut platform_zip, &mut File::create(&temporary)?)?;
    if !matches_hash(&temporary, payload_sha256) {
        return Err("The SMAPI platform payload does not match the pinned SHA-256.".into());
    }
    fs::rename(temporary, payload)?;
    if archive_path == download {
        drop(platform_zip);
        drop(archive);
        fs::remove_file(download)?;
    }
    Ok(())
}

fn matches_hash(path: &Path, expected: &str) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut digest = Sha256::new();
    io::copy(&mut file, &mut digest).is_ok() && format!("{:x}", digest.finalize()) == expected
}
