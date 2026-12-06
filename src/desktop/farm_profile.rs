use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::assets::{
    self,
    farmer_portrait::{self, Appearance},
};

const METADATA_LIMIT: u64 = 2 * 1024 * 1024;
const SEASONS: [&str; 4] = ["Spring", "Summer", "Fall", "Winter"];

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SaveInfo {
    #[serde(skip)]
    scene_key: String,
    name: String,
    farm_name: String,
    milliseconds_played: u64,
    total_money_earned: Option<u64>,
    money: Option<i64>,
    use_separate_wallets: bool,
    achievements: Option<Achievements>,
    day_of_month_for_save_game: u32,
    season_for_save_game: Option<usize>,
    year_for_save_game: u32,
    is_male: Option<bool>,
    hair: i32,
    skin: i32,
    hairstyle_color: Option<Rgb>,
    new_eye_color: Option<Rgb>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Achievements {
    #[serde(rename = "int")]
    ids: BTreeSet<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "UPPERCASE")]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}

impl From<&Rgb> for [u8; 3] {
    fn from(color: &Rgb) -> Self {
        [color.r, color.g, color.b]
    }
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Summary {
    version: u8,
    avatar: Avatar,
    farm: Farm,
    #[serde(skip)]
    pub(super) scene_key: String,
    #[serde(skip)]
    pub(super) save_folder: PathBuf,
}

pub(super) fn web_url() -> Result<Option<Url>> {
    let value = std::env::var("JUNIBOOT_PROFILE_URL")
        .ok()
        .or_else(|| option_env!("JUNIBOOT_PROFILE_URL").map(str::to_owned));
    let Some(value) = value.filter(|value| !value.trim().is_empty()) else {
        return Ok(None);
    };
    let url = Url::parse(value.trim()).context("Invalid Juniboot profile website address")?;
    let local = matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    ensure!(
        (url.scheme() == "https" || (url.scheme() == "http" && local))
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none(),
        "Use an HTTPS address for the Juniboot profile website, or a local preview address"
    );
    Ok(Some(url))
}

pub(super) fn transfer_url(mut url: Url, summary: &Summary, scene: Option<&str>) -> Result<Url> {
    let encoded = URL_SAFE_NO_PAD.encode(serde_json::to_vec(summary)?);
    let mut fragment = format!("profile-data={encoded}");
    if let Some(scene) = scene {
        fragment.push_str("&scene=");
        fragment.push_str(scene);
    }
    url.set_fragment(Some(&fragment));
    Ok(url)
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Avatar {
    name: String,
    played_milliseconds: u64,
    portrait_png: Option<String>,
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Farm {
    name: String,
    date: Option<FarmDate>,
    played_milliseconds: u64,
    balance: Option<i64>,
    lifetime_earnings: Option<u64>,
    days_elapsed: Option<u64>,
    achievements: Option<usize>,
    separate_wallets: bool,
    household: Option<details::Household>,
}

#[derive(Clone, PartialEq, Serialize)]
struct FarmDate {
    day: u32,
    season: &'static str,
    year: u32,
}

pub(super) fn save_root(config: PathBuf) -> PathBuf {
    config.join("StardewValley").join("Saves")
}

pub(super) fn isolated_roots(workspace: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(workspace.join("profiles"))
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_dir())
                && uuid::Uuid::try_parse_ascii(entry.file_name().as_encoded_bytes()).is_ok()
        })
        .map(|entry| save_root(entry.path().join("saves/config")))
}

pub(super) fn shared_roots() -> Vec<PathBuf> {
    #[cfg(windows)]
    return dirs::config_dir().map(save_root).into_iter().collect();

    #[cfg(not(windows))]
    {
        let mut roots = Vec::new();
        if let Some(config) = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
        {
            roots.push(save_root(config));
        }
        if let Some(home) = dirs::home_dir() {
            let standard = save_root(home.join(".config"));
            if !roots.contains(&standard) {
                roots.push(standard);
            }
            #[cfg(target_os = "linux")]
            roots.push(save_root(
                home.join(".var/app/com.valvesoftware.Steam/.config"),
            ));
        }
        roots
    }
}

#[derive(Clone, Copy, PartialEq)]
struct FileStamp {
    length: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    inode: u64,
}

#[derive(Clone, Copy, PartialEq)]
struct SaveStamp {
    info: FileStamp,
    primary: FileStamp,
}

fn file_stamp(path: &Path) -> Option<FileStamp> {
    let metadata = path.symlink_metadata().ok()?;
    if !metadata.is_file() {
        return None;
    }
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    Some(FileStamp {
        length: metadata.len(),
        modified: metadata.modified().ok(),
        #[cfg(unix)]
        inode: metadata.ino(),
    })
}

fn save_stamp(folder: &Path) -> Option<SaveStamp> {
    let info = file_stamp(&folder.join("SaveGameInfo"))?;
    (info.length <= METADATA_LIMIT).then_some(SaveStamp {
        info,
        primary: file_stamp(&folder.join(folder.file_name()?))?,
    })
}

fn read_save(folder: &Path) -> Option<SaveInfo> {
    let mut bytes = Vec::new();
    File::open(folder.join("SaveGameInfo"))
        .ok()?
        .take(METADATA_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    let mut save: SaveInfo = quick_xml::de::from_reader(bytes.as_slice()).ok()?;
    save.scene_key = format!("{:x}", Sha256::digest(&bytes));
    save.name = display_name(&save.name);
    save.farm_name = display_name(&save.farm_name);
    (!save.name.is_empty() && !save.farm_name.is_empty()).then_some(save)
}

fn display_name(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(80)
        .collect()
}

fn calendar(save: &SaveInfo) -> (u32, Option<usize>, u32) {
    (
        save.year_for_save_game,
        save.season_for_save_game,
        save.day_of_month_for_save_game,
    )
}

struct CachedSave {
    stamp: Option<SaveStamp>,
    data: Option<SaveInfo>,
    failed_stamp: Option<SaveStamp>,
}

#[derive(Default)]
pub(super) struct SaveIndex {
    saves: BTreeMap<PathBuf, CachedSave>,
    game: Option<PathBuf>,
    portrait: Option<(Appearance, Option<String>)>,
    household: Option<(PathBuf, FileStamp, Option<details::Household>)>,
    summary: Option<Summary>,
}

impl SaveIndex {
    pub(super) fn refresh(&mut self, roots: &[PathBuf], game: Option<&Path>) -> Option<Summary> {
        let folders: BTreeSet<_> = roots
            .iter()
            .filter_map(|root| fs::read_dir(root).ok())
            .flatten()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect();
        let mut changed = self.game.as_deref() != game;
        if changed {
            self.game = game.map(Path::to_owned);
            self.portrait = None;
        }
        let count = self.saves.len();
        self.saves.retain(|folder, _| folders.contains(folder));
        changed |= self.saves.len() != count;

        for folder in folders {
            let stamp = save_stamp(&folder);
            let record = self.saves.entry(folder.clone()).or_insert(CachedSave {
                stamp: None,
                data: None,
                failed_stamp: None,
            });
            if record.stamp == stamp {
                record.failed_stamp = None;
                continue;
            }

            let data = stamp.and_then(|_| read_save(&folder));
            if stamp.is_some() && save_stamp(&folder) != stamp {
                continue;
            }
            if data.is_none() && stamp.is_some() && record.failed_stamp != stamp {
                // A game or cloud client may still be writing the two files.
                record.failed_stamp = stamp;
                continue;
            }

            changed |= data.is_some() || record.data.is_some();
            record.stamp = stamp;
            record.data = data;
            record.failed_stamp = None;
        }
        if changed {
            self.update_summary();
        }
        self.summary.clone()
    }

    fn update_summary(&mut self) {
        let best = self
            .saves
            .iter()
            .filter_map(|(folder, save)| Some((folder, save.data.as_ref()?, save.stamp?.primary)))
            .max_by_key(|(_, save, _)| {
                (
                    save.total_money_earned,
                    calendar(save),
                    save.milliseconds_played,
                )
            });
        let Some((folder, best, primary_stamp)) = best else {
            self.summary = None;
            self.portrait = None;
            self.household = None;
            return;
        };
        let appearance = Appearance {
            is_male: best.is_male.unwrap_or(true),
            skin: best.skin,
            hair: best.hair,
            hair_color: best.hairstyle_color.as_ref().map(Into::into),
            eye_color: best.new_eye_color.as_ref().map(Into::into),
        };
        if self
            .portrait
            .as_ref()
            .is_none_or(|(current, _)| *current != appearance)
        {
            let portrait = self
                .game
                .as_deref()
                .and_then(assets::content_directory)
                .and_then(|content| farmer_portrait::render(&content, &appearance).ok());
            self.portrait = Some((appearance, portrait));
        }
        let (year, season, day) = calendar(best);
        let date = season
            .and_then(|index| SEASONS.get(index))
            .filter(|_| year > 0 && (1..=28).contains(&day))
            .map(|season| FarmDate { day, season, year });
        let days_elapsed = date.as_ref().and_then(|_| {
            Some(u64::from(year - 1) * 112 + season? as u64 * 28 + u64::from(day - 1))
        });
        if self
            .household
            .as_ref()
            .is_none_or(|(path, stamp, _)| path != folder || *stamp != primary_stamp)
            && let Some(slot) = folder.file_name()
        {
            let primary = folder.join(slot);
            let details = details::read(&primary);
            if file_stamp(&primary) == Some(primary_stamp) {
                self.household = Some((folder.clone(), primary_stamp, details));
            }
        }

        self.summary = Some(Summary {
            version: 1,
            scene_key: best.scene_key.clone(),
            save_folder: folder.clone(),
            avatar: Avatar {
                name: best.name.clone(),
                played_milliseconds: best.milliseconds_played,
                portrait_png: self
                    .portrait
                    .as_ref()
                    .and_then(|(_, portrait)| portrait.clone()),
            },
            farm: Farm {
                name: best.farm_name.clone(),
                date,
                played_milliseconds: best.milliseconds_played,
                balance: best.money,
                lifetime_earnings: best.total_money_earned,
                days_elapsed,
                achievements: best
                    .achievements
                    .as_ref()
                    .map(|progress| progress.ids.len()),
                separate_wallets: best.use_separate_wallets,
                household: self
                    .household
                    .as_ref()
                    .filter(|(path, stamp, _)| path == folder && *stamp == primary_stamp)
                    .and_then(|(_, _, data)| data.clone()),
            },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_the_portrait_owner_when_another_save_becomes_the_highest_earner() {
        let temp = tempfile::tempdir().unwrap();
        for (name, played, earned, money) in
            [("First", 7200, 1000, 10000), ("Second", 3000, 2000, 50)]
        {
            let folder = temp.path().join(name);
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join(name), "").unwrap();
            fs::write(folder.join("SaveGameInfo"), format!(
                "<Farmer><name>{name}</name><farmName>{name} Farm</farmName><millisecondsPlayed>{played}</millisecondsPlayed><money>{money}</money><totalMoneyEarned>{earned}</totalMoneyEarned><dayOfMonthForSaveGame>7</dayOfMonthForSaveGame><seasonForSaveGame>2</seasonForSaveGame><yearForSaveGame>3</yearForSaveGame><hairstyleColor><R>80</R><G>120</G><B>60</B><A>255</A></hairstyleColor></Farmer>"
            )).unwrap();
        }
        let roots = [temp.path().to_owned()];
        let mut index = SaveIndex::default();
        let summary = index.refresh(&roots, None).unwrap();
        assert_eq!(summary.avatar.name, "Second");
        assert_eq!(summary.farm.name, "Second Farm");
        assert_eq!(summary.farm.balance, Some(50));
        assert_eq!(summary.farm.lifetime_earnings, Some(2000));
        assert_eq!(summary.farm.date.unwrap().season, "Fall");

        let first = temp.path().join("First/SaveGameInfo");
        let text = fs::read_to_string(&first).unwrap();
        fs::write(first, text.replace(">1000<", ">12500<")).unwrap();
        let updated = index.refresh(&roots, None).unwrap();
        assert_eq!(updated.avatar.name, "First");
        assert_eq!(updated.farm.balance, Some(10000));
        assert_eq!(updated.farm.lifetime_earnings, Some(12500));

        fs::remove_dir_all(temp.path().join("First")).unwrap();
        assert_eq!(index.refresh(&roots, None).unwrap().avatar.name, "Second");
    }

    #[test]
    #[ignore = "requires an installed copy of Stardew Valley and local saves"]
    fn renders_a_stock_portrait_from_the_highest_earning_local_save() {
        let install = super::super::game::detect().unwrap();
        let summary = SaveIndex::default()
            .refresh(&shared_roots(), Some(&install.path))
            .unwrap();
        assert!(
            summary.farm.days_elapsed.is_some(),
            "the local save should have a calendar"
        );
        assert!(
            summary.farm.achievements.is_some(),
            "the local save should have achievements"
        );
        assert!(
            summary.farm.household.is_some(),
            "the local save should expose its household"
        );
        assert!(
            summary
                .avatar
                .portrait_png
                .unwrap()
                .starts_with("iVBORw0KGgo")
        );
    }
}
mod details;
