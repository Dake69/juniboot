use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use reqwest::Url;
use serde::Serialize;

use super::{farm_perfection, farm_profile::Summary};

const MAP_BYTES: u64 = 6 * 1024 * 1024;
const WALK_BYTES: u64 = 128 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Scene {
    map_png: String,
    walk_png: String,
    walk_away_png: String,
    width: u32,
    height: u32,
}

#[derive(Serialize)]
pub(super) struct Export<'a> {
    #[serde(flatten)]
    pub summary: &'a Summary,
    pub scene: Option<Scene>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub perfection: Option<farm_perfection::Report>,
}

#[derive(Serialize)]
pub(super) struct Transfer<'a> {
    #[serde(flatten)]
    pub summary: &'a Summary,
    // Keep scene fields at the top level for older versions of the website.
    #[serde(flatten)]
    pub scene: Option<Scene>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub perfection: Option<farm_perfection::Report>,
}

pub(super) fn root(workspace: &Path) -> PathBuf {
    workspace.join("farm-scenes-v2")
}

pub(super) fn available(workspace: &Path, summary: &Summary) -> bool {
    root(workspace)
        .join(&summary.scene_key)
        .join("walk-away.png")
        .is_file()
}

fn png(path: &Path, limit: u64) -> Result<(Vec<u8>, u32, u32)> {
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit && bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "Invalid farm scene image"
    );
    let header = bytes.get(12..24).context("Incomplete farm scene PNG")?;
    ensure!(&header[..4] == b"IHDR", "Invalid farm scene PNG header");
    let width = u32::from_be_bytes(header[4..8].try_into()?);
    let height = u32::from_be_bytes(header[8..].try_into()?);
    ensure!(
        (1..=3072).contains(&width) && (1..=3072).contains(&height),
        "Farm scene dimensions are out of range"
    );
    Ok((bytes, width, height))
}

pub(super) fn read(workspace: &Path, summary: &Summary) -> Result<Option<Scene>> {
    let images = root(workspace).join(&summary.scene_key);
    if !images.is_dir() {
        return Ok(None);
    }
    let (map, width, height) = png(&images.join("farm.png"), MAP_BYTES)?;
    let (walk, walk_width, walk_height) = png(&images.join("walk.png"), WALK_BYTES)?;
    let (away, away_width, away_height) = png(&images.join("walk-away.png"), WALK_BYTES)?;
    ensure!(
        (walk_width, walk_height) == (128, 48) && (away_width, away_height) == (128, 48),
        "Invalid farmer animation dimensions"
    );
    Ok(Some(Scene {
        map_png: STANDARD.encode(map),
        walk_png: STANDARD.encode(walk),
        walk_away_png: STANDARD.encode(away),
        width,
        height,
    }))
}

pub(super) fn copy_save(summary: &Summary, saves: &Path) -> Result<String> {
    let slot = summary
        .save_folder
        .file_name()
        .and_then(|name| name.to_str())
        .context("The saved farm folder needs a UTF-8 name")?;
    let destination = saves.join(slot);
    fs::create_dir_all(&destination)?;
    for name in [slot, "SaveGameInfo"] {
        let source = summary.save_folder.join(name);
        ensure!(
            source.symlink_metadata()?.is_file(),
            "The saved farm is missing required files"
        );
        fs::copy(source, destination.join(name))?;
    }
    Ok(slot.to_owned())
}

pub(super) fn handoff(website: &Url, payload: impl Serialize) -> Result<String> {
    let data = serde_json::to_vec(&payload)?;
    let origin = website.origin().ascii_serialization();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let mut bytes = [0; 24];
    getrandom::fill(&mut bytes)
        .map_err(|error| anyhow::anyhow!("Creating the local farm profile transfer: {error}"))?;
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let path = format!("/scene/{token}");
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(90);
        while Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    if respond(&mut stream, &path, &origin, &data).unwrap_or(false) {
                        break;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(75))
                }
                Err(_) => break,
            }
        }
    });
    Ok(format!("{port}.{token}"))
}

fn respond(stream: &mut TcpStream, path: &str, origin: &str, data: &[u8]) -> Result<bool> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(4)))?;
    let mut reader = BufReader::new((&*stream).take(8192));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut request = line.split_whitespace();
    let method = request.next();
    let get = method == Some("GET");
    let permitted = (get || method == Some("OPTIONS")) && request.next() == Some(path);
    let mut same_origin = false;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((header, value)) = line.split_once(':')
            && header.eq_ignore_ascii_case("origin")
        {
            same_origin = value.trim() == origin;
        }
    }
    if !permitted || !same_origin {
        stream.write_all(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )?;
        return Ok(false);
    }
    let (status, body) = if get {
        ("200 OK", data)
    } else {
        ("204 No Content", &[][..])
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nAccess-Control-Allow-Origin: {origin}\r\nAccess-Control-Allow-Methods: GET, OPTIONS\r\nAccess-Control-Allow-Private-Network: true\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    Ok(get)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farm_scene_handoff_requires_the_configured_origin_and_ticket() {
        let website = Url::parse("http://127.0.0.1:5180/").unwrap();
        let scene = Scene {
            map_png: "map".into(),
            walk_png: "walk".into(),
            walk_away_png: "away".into(),
            width: 2560,
            height: 2080,
        };
        let ticket = handoff(&website, scene).unwrap();
        let (port, token) = ticket.split_once('.').unwrap();
        let client = reqwest::blocking::Client::builder()
            .no_proxy()
            .build()
            .unwrap();
        let url = format!("http://127.0.0.1:{port}/scene/{token}");
        let denied = client
            .get(&url)
            .header("Origin", "https://example.com")
            .send()
            .unwrap();
        assert_eq!(denied.status(), 404);
        let response = client
            .get(url)
            .header("Origin", "http://127.0.0.1:5180")
            .send()
            .unwrap();
        assert_eq!(
            response.headers()["access-control-allow-origin"],
            "http://127.0.0.1:5180"
        );
        let supplied: serde_json::Value = response.json().unwrap();
        assert_eq!(supplied["height"], 2080);
    }
}
