use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::assets::{
    self,
    farmer_portrait::{self, Appearance, ItemIcons},
};

use super::farm_perfection;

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
    gender: Option<String>,
    #[serde(rename = "Gender")]
    gender_display: Option<String>,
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
    pub(super) perfection: Option<Arc<farm_perfection::Report>>,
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

pub(super) fn transfer_url(
    mut url: Url,
    summary: &Summary,
    ticket: &str,
    has_scene: bool,
) -> Result<Url> {
    let mut preview = summary.clone();
    if let Some(household) = &mut preview.farm.household {
        household.residents.clear();
    }
    let mut data = serde_json::to_vec(&preview)?;
    if data.len() > 8192 {
        preview.farm.household = None;
        data = serde_json::to_vec(&preview)?;
    }
    let encoded = URL_SAFE_NO_PAD.encode(data);
    let key = if has_scene { "scene" } else { "details" };
    url.set_fragment(Some(&format!("profile-data={encoded}&{key}={ticket}")));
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

fn male_sprite(
    is_male: Option<bool>,
    gender: Option<&str>,
    gender_display: Option<&str>,
) -> Option<bool> {
    is_male.or_else(|| match gender.or(gender_display)? {
        "Male" => Some(true),
        "Female" => Some(false),
        _ => None,
    })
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
    perfection: Option<Arc<farm_perfection::Report>>,
    failed_stamp: Option<SaveStamp>,
}

struct CachedDetails {
    folder: PathBuf,
    stamp: FileStamp,
    household: Option<details::Household>,
    perfection: Option<Arc<farm_perfection::Report>>,
}

#[derive(Default)]
pub(super) struct SaveIndex {
    saves: BTreeMap<PathBuf, CachedSave>,
    game: Option<PathBuf>,
    portrait: Option<(Appearance, Option<String>)>,
    details: Option<CachedDetails>,
    icons: Option<ItemIcons>,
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
            self.details = None;
            self.icons = game
                .and_then(assets::content_directory)
                .map(|content| ItemIcons::open(&content));
        }
        let count = self.saves.len();
        self.saves.retain(|folder, _| folders.contains(folder));
        changed |= self.saves.len() != count;

        for folder in folders {
            let stamp = save_stamp(&folder);
            let record = self.saves.entry(folder.clone()).or_insert(CachedSave {
                stamp: None,
                data: None,
                perfection: None,
                failed_stamp: None,
            });
            if record.stamp == stamp {
                record.failed_stamp = None;
                continue;
            }

            let data = stamp.and_then(|_| read_save(&folder));
            let perfection = data.as_ref().and_then(|_| {
                let slot = folder.file_name()?;
                farm_perfection::read(&folder.join(slot)).ok().map(Arc::new)
            });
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
            record.perfection = perfection;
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
            .filter_map(|(folder, save)| {
                Some((
                    folder,
                    save.data.as_ref()?,
                    save.stamp?.primary,
                    save.perfection.as_ref(),
                ))
            })
            .max_by_key(|(_, save, _, perfection)| {
                (
                    perfection.map(|report| report.rank()),
                    save.total_money_earned,
                    calendar(save),
                    save.milliseconds_played,
                )
            });
        let Some((folder, best, primary_stamp, perfection)) = best else {
            self.summary = None;
            self.portrait = None;
            self.details = None;
            return;
        };
        let appearance = Appearance {
            is_male: male_sprite(
                best.is_male,
                best.gender.as_deref(),
                best.gender_display.as_deref(),
            )
            .unwrap_or(true),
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
            .details
            .as_ref()
            .is_none_or(|cached| cached.folder != *folder || cached.stamp != primary_stamp)
            && let Some(slot) = folder.file_name()
        {
            let primary = folder.join(slot);
            let content = self.game.as_deref().and_then(assets::content_directory);
            let household = details::read(&primary, content.as_deref());
            let perfection = perfection.map(|report| match &self.icons {
                Some(icons) => Arc::new(report.with_icons(icons, content.as_deref())),
                None => Arc::clone(report),
            });
            if file_stamp(&primary) == Some(primary_stamp) {
                self.details = Some(CachedDetails {
                    folder: folder.clone(),
                    stamp: primary_stamp,
                    household,
                    perfection,
                });
            }
        }
        let details = self
            .details
            .as_ref()
            .filter(|cached| cached.folder == *folder && cached.stamp == primary_stamp);

        self.summary = Some(Summary {
            version: 1,
            scene_key: best.scene_key.clone(),
            perfection: details.and_then(|cached| cached.perfection.clone()),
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
                household: details.and_then(|cached| cached.household.clone()),
            },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reranks_shared_and_isolated_saves_when_perfection_changes() {
        let directory = tempfile::tempdir().unwrap();
        let roots = ["shared", "isolated"].map(|name| directory.path().join(name));
        let slots = [roots[0].join("First"), roots[1].join("Second")];
        for (slot, (name, earnings)) in slots.iter().zip([("First", 9000), ("Second", 50)]) {
            fs::create_dir_all(slot).unwrap();
            fs::write(slot.join("SaveGameInfo"), format!(
                "<Farmer><name>{name}</name><farmName>{name} Farm</farmName><totalMoneyEarned>{earnings}</totalMoneyEarned></Farmer>"
            )).unwrap();
            fs::write(
                slot.join(name),
                format!("<SaveGame><player><name>{name}</name></player></SaveGame>"),
            )
            .unwrap();
        }
        let mut index = SaveIndex::default();
        assert_eq!(index.refresh(&roots, None).unwrap().avatar.name, "First");

        fs::write(slots[1].join("Second"), "<SaveGame><player><name>Second</name><farmingLevel>10</farmingLevel></player></SaveGame>").unwrap();
        let best = index.refresh(&roots, None).unwrap();
        assert_eq!(best.avatar.name, "Second");
        assert_eq!(
            serde_json::to_value(best.perfection.as_deref().unwrap()).unwrap()["score"],
            100
        );

        fs::write(slots[0].join("First"), "<SaveGame><player><name>First</name></player><perfectionWaivers>1</perfectionWaivers></SaveGame>").unwrap();
        assert_eq!(index.refresh(&roots, None).unwrap().avatar.name, "Second");

        fs::write(slots[0].join("First"), "<SaveGame><player><name>First</name></player><perfectionWaivers>2</perfectionWaivers></SaveGame>").unwrap();
        assert_eq!(index.refresh(&roots, None).unwrap().avatar.name, "First");
    }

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
    fn keeps_seven_farmhands_an_npc_spouse_and_a_pet_in_the_farm_profile() {
        use super::super::farm_scene::{self, Export, Transfer};

        let root = tempfile::tempdir().unwrap();
        let slot = root.path().join("Meadow_123");
        fs::create_dir(&slot).unwrap();
        fs::write(
            slot.join("SaveGameInfo"),
            "<Farmer><name>Willow</name><farmName>Meadow Farm</farmName></Farmer>",
        )
        .unwrap();
        let farmhands = ["Willow", "Leah", "Fern", "Rowan", "Moss", "Ash", "Wren"]
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                format!(
                    "<Farmer><name>{name}</name><UniqueMultiplayerID>{}</UniqueMultiplayerID></Farmer>",
                    index + 1
                )
            })
            .collect::<String>();
        fs::write(
            slot.join("Meadow_123"),
            format!(
                r#"<SaveGame xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
                <player><name>Willow</name><UniqueMultiplayerID>1</UniqueMultiplayerID>
                  <friendshipData><item><key><string>Leah</string></key>
                    <value><Friendship><Status>Married</Status></Friendship></value>
                  </item></friendshipData>
                </player>
                <farmhands>{farmhands}</farmhands>
                <locations><GameLocation>
                  <buildings>
                    <Building><indoors><farmhand><name>Fern</name><UniqueMultiplayerID>3</UniqueMultiplayerID></farmhand></indoors></Building>
                    <Building><indoors><farmhand><name>Birch</name><UniqueMultiplayerID>8</UniqueMultiplayerID></farmhand></indoors></Building>
                  </buildings>
                  <characters><NPC xsi:type="Pet"><name>Hazel</name><petType>Dog</petType><whichBreed>3</whichBreed></NPC></characters>
                </GameLocation></locations>
            </SaveGame>"#
            ),
        )
        .unwrap();
        let summary = SaveIndex::default()
            .refresh(&[root.path().to_owned()], None)
            .unwrap();
        let exported = serde_json::to_value(Export {
            summary: &summary,
            scene: None,
            perfection: None,
        })
        .unwrap();
        let household = &exported["farm"]["household"];
        assert_eq!(
            household["farmhands"],
            serde_json::json!(["Leah", "Fern", "Rowan", "Moss", "Ash", "Wren", "Birch"])
        );
        assert_eq!(
            household["partner"],
            serde_json::json!({"name": "Leah", "roommate": false})
        );
        let residents = household["residents"].as_array().unwrap();
        assert_eq!(residents.len(), 9);
        assert!(
            residents[..7]
                .iter()
                .all(|resident| resident["role"] == "farmhand")
        );
        assert_eq!(
            residents[7],
            serde_json::json!({"name": "Leah", "role": "spouse"})
        );
        assert_eq!(
            residents[8],
            serde_json::json!({"name": "Hazel", "role": "pet"})
        );

        let origin = "http://127.0.0.1:5180";
        let website = Url::parse(origin).unwrap();
        let ticket = farm_scene::handoff(
            &website,
            Transfer {
                summary: &summary,
                scene: None,
                perfection: None,
            },
        )
        .unwrap();
        let url = transfer_url(website, &summary, &ticket, false).unwrap();
        let (encoded, supplied_ticket) = url
            .fragment()
            .unwrap()
            .strip_prefix("profile-data=")
            .unwrap()
            .split_once("&details=")
            .unwrap();
        assert_eq!(supplied_ticket, ticket);
        let preview: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(encoded).unwrap()).unwrap();
        assert!(preview["farm"]["household"].get("residents").is_none());

        let (port, token) = ticket.split_once('.').unwrap();
        let transferred: serde_json::Value = reqwest::blocking::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(format!("http://127.0.0.1:{port}/scene/{token}"))
            .header("Origin", origin)
            .send()
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(&transferred["farm"]["household"], household);
    }

    #[test]
    #[ignore = "requires an installed copy of Stardew Valley and local saves"]
    fn renders_stock_portraits_for_the_best_local_save() {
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
        let report = serde_json::to_value(summary.perfection.as_deref().unwrap()).unwrap();
        let is_icon = |value: &serde_json::Value| {
            value
                .as_str()
                .is_some_and(|icon| icon.starts_with("iVBORw0KGgo") && icon.len() <= 6000)
        };
        let categories = report["categories"].as_array().unwrap();
        assert_eq!(categories.len(), 16);
        assert!(categories.iter().all(|category| is_icon(&category["icon"])));
        for name in ["Abigail", "Carrot", "Moss Soup", "Gold Clock", "Slimes"] {
            let entry = categories
                .iter()
                .flat_map(|category| category["entries"].as_array().unwrap())
                .find(|entry| entry["name"] == name)
                .unwrap();
            assert!(is_icon(&entry["icon"]), "Missing sprite for {name}");
        }
    }
}
mod details;
