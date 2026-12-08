use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::sync::OnceLock;

use anyhow::{Result, ensure};
use serde::Deserialize;

use super::{Category, Entry, Report, Sprite};
use crate::assets::farmer_portrait::ItemSheet;

const SAVE_LIMIT: u64 = 128 * 1024 * 1024;
static CATALOG: OnceLock<Catalog> = OnceLock::new();

#[derive(Deserialize)]
struct Catalog {
    shipping: Vec<Item>,
    fish: Vec<Item>,
    cooking: Vec<Item>,
    crafting: Vec<Item>,
    friends: Vec<Goal>,
    monsters: Vec<Goal>,
    achievements: Vec<Achievement>,
    walnuts: Vec<Goal>,
    museum: Vec<Item>,
    upgrades: Vec<Goal>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    name: String,
    key: Option<String>,
    hint: Option<String>,
    sprite: Option<usize>,
    #[serde(default)]
    big: bool,
    #[serde(default)]
    expanded: bool,
}

impl Item {
    fn entry(&self, done: bool, detail: Option<String>) -> Entry {
        let detail = match (detail, self.hint.as_deref()) {
            (Some(detail), Some(hint)) => Some(format!("{detail} · {hint}")),
            (None, Some(hint)) => Some(hint.to_owned()),
            (detail, None) => detail,
        };
        let mut entry = Entry::new(&self.name, done, detail);
        entry.sprite = self.sprite.map(|index| {
            let sheet = if self.big {
                ItemSheet::Craftables
            } else if self.expanded {
                ItemSheet::Expanded
            } else {
                ItemSheet::Objects
            };
            Sprite::Item(sheet, index)
        });
        entry
    }
}

#[derive(Deserialize)]
struct Achievement {
    id: i32,
    name: String,
    hint: String,
}

#[derive(Deserialize)]
struct Goal {
    #[serde(default)]
    id: String,
    name: String,
    #[serde(default)]
    target: u32,
    #[serde(default)]
    keys: Vec<String>,
    hint: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct List<T> {
    #[serde(rename = "item")]
    items: Vec<T>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Key {
    string: Option<String>,
    int: Option<i32>,
}

impl Key {
    fn into_string(self) -> Option<String> {
        self.string
            .or_else(|| self.int.map(|value| value.to_string()))
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct NumberPair {
    key: Key,
    value: Number,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Number {
    int: u32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct BoolPair {
    key: Key,
    value: SavedBool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SavedBool {
    boolean: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct FishPair {
    key: Key,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct FriendshipPair {
    key: Key,
    value: Friendship,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Friendship {
    #[serde(rename = "Friendship")]
    data: FriendshipPoints,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct FriendshipPoints {
    #[serde(rename = "Points")]
    points: u32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Ids {
    int: BTreeSet<i32>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Strings {
    string: BTreeSet<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Stats {
    specific_monsters_killed: List<NumberPair>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Farmer {
    name: String,
    #[serde(rename = "UniqueMultiplayerID")]
    id: i64,
    is_customized: Option<bool>,
    basic_shipped: List<NumberPair>,
    fish_caught: List<FishPair>,
    cooking_recipes: List<NumberPair>,
    recipes_cooked: List<NumberPair>,
    crafting_recipes: List<NumberPair>,
    friendship_data: List<FriendshipPair>,
    stats: Stats,
    achievements: Ids,
    secret_notes_seen: Ids,
    mail_received: Strings,
    mail_for_tomorrow: Strings,
    chest_consumed_mine_levels: List<BoolPair>,
    has_completed_all_monster_slayer_quests: bool,
    farming_level: u32,
    mining_level: u32,
    foraging_level: u32,
    fishing_level: u32,
    combat_level: u32,
    luck_level: u32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Locations {
    #[serde(rename = "GameLocation")]
    entries: Vec<Location>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Location {
    buildings: Buildings,
    museum_pieces: List<Donation>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Donation {
    value: Key,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Buildings {
    #[serde(rename = "Building")]
    entries: Vec<Building>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Building {
    building_type: String,
    days_of_construction_left: i32,
    indoors: Cabin,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Cabin {
    farmhand: Option<Farmer>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Farmhands {
    #[serde(rename = "Farmer")]
    entries: Vec<Farmer>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct World {
    player: Farmer,
    farmhands: Farmhands,
    locations: Locations,
    golden_walnuts_found: u32,
    perfection_waivers: u32,
    collected_nut_tracker: Strings,
    limited_nut_drops: List<NumberPair>,
    golden_coconut_cracked: bool,
}

struct Player {
    name: String,
    shipped: BTreeMap<String, u32>,
    fish: BTreeSet<String>,
    cooking: BTreeMap<String, u32>,
    cooked: BTreeMap<String, u32>,
    crafting: BTreeMap<String, u32>,
    monster_kills: BTreeMap<String, u32>,
    friendship: BTreeMap<String, u32>,
    achievements: BTreeSet<i32>,
    notes: BTreeSet<i32>,
    mail: BTreeSet<String>,
    stardrop_chest: bool,
    monster_hero: bool,
    skills: [u32; 5],
    level: u32,
}

fn counters(list: List<NumberPair>) -> BTreeMap<String, u32> {
    list.items
        .into_iter()
        .filter_map(|pair| Some((pair.key.into_string()?, pair.value.int)))
        .collect()
}

fn item_id(id: &str) -> &str {
    id.strip_prefix("(O)").unwrap_or(id)
}

impl From<Farmer> for Player {
    fn from(farmer: Farmer) -> Self {
        let skills = [
            farmer.farming_level,
            farmer.mining_level,
            farmer.foraging_level,
            farmer.fishing_level,
            farmer.combat_level,
        ];
        let level =
            (skills.iter().copied().map(u64::from).sum::<u64>() + u64::from(farmer.luck_level)) / 2;
        Self {
            name: farmer.name,
            shipped: counters(farmer.basic_shipped),
            fish: farmer
                .fish_caught
                .items
                .into_iter()
                .filter_map(|fish| fish.key.into_string().map(|id| item_id(&id).to_owned()))
                .collect(),
            cooking: counters(farmer.cooking_recipes),
            cooked: counters(farmer.recipes_cooked),
            crafting: counters(farmer.crafting_recipes),
            monster_kills: counters(farmer.stats.specific_monsters_killed),
            friendship: farmer
                .friendship_data
                .items
                .into_iter()
                .filter_map(|row| Some((row.key.into_string()?, row.value.data.points)))
                .collect(),
            achievements: farmer.achievements.int,
            notes: farmer.secret_notes_seen.int,
            mail: farmer
                .mail_received
                .string
                .into_iter()
                .chain(
                    farmer
                        .mail_for_tomorrow
                        .string
                        .into_iter()
                        .map(|mail| mail.split('%').next().unwrap_or_default().to_owned()),
                )
                .collect(),
            stardrop_chest: farmer
                .chest_consumed_mine_levels
                .items
                .into_iter()
                .any(|pair| pair.key.int == Some(100) && pair.value.boolean),
            monster_hero: farmer.has_completed_all_monster_slayer_quests,
            skills,
            level: level.min(u64::from(u32::MAX)) as u32,
        }
    }
}

pub(in crate::desktop) fn read(primary: &Path) -> Result<Report> {
    let file = File::open(primary)?;
    ensure!(
        file.metadata()?.len() <= SAVE_LIMIT,
        "The farm save is too large to analyze"
    );
    let world: World = quick_xml::de::from_reader(BufReader::new(file.take(SAVE_LIMIT + 1)))?;
    ensure!(
        !world.player.name.trim().is_empty(),
        "The save has no host player"
    );
    let catalog = CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("catalog-1.6.json")).expect("valid stock game catalog")
    });
    Ok(build(world, catalog))
}

fn build(mut world: World, catalog: &Catalog) -> Report {
    let buildings: BTreeSet<_> = world
        .locations
        .entries
        .iter()
        .flat_map(|location| &location.buildings.entries)
        .filter(|building| building.days_of_construction_left <= 0)
        .map(|building| building.building_type.clone())
        .collect();
    let donations: BTreeSet<_> = world
        .locations
        .entries
        .iter_mut()
        .flat_map(|location| std::mem::take(&mut location.museum_pieces.items))
        .filter_map(|entry| entry.value.into_string())
        .collect();
    let farms = world
        .locations
        .entries
        .into_iter()
        .flat_map(|location| location.buildings.entries)
        .filter_map(|building| building.indoors.farmhand);
    let mut ids = BTreeSet::from([world.player.id]);
    let mut players = vec![Player::from(world.player)];
    players.extend(
        world
            .farmhands
            .entries
            .into_iter()
            .chain(farms)
            .filter(|f| {
                f.id != 0
                    && !f.name.trim().is_empty()
                    && f.is_customized != Some(false)
                    && ids.insert(f.id)
            })
            .map(Player::from),
    );
    let host = &players[0];

    let camp = [
        "Earth Obelisk",
        "Water Obelisk",
        "Desert Obelisk",
        "Island Obelisk",
    ];
    let building_entry = |id: &'static str| {
        Entry::new(id, buildings.contains(id), None).with_sprite(Sprite::Building(id))
    };
    let walnuts = counters(world.limited_nut_drops);
    let found = world.golden_walnuts_found.min(130);

    let mut groups = vec![
        best(&players, "Produce & forage shipped", 15, |p| {
            catalog
                .shipping
                .iter()
                .map(|i| {
                    i.entry(
                        p.shipped.contains_key(&i.id)
                            || p.shipped.contains_key(&format!("(O){}", i.id)),
                        None,
                    )
                })
                .collect()
        }),
        collection(
            "Obelisks",
            4,
            None,
            camp.into_iter().map(building_entry).collect(),
        ),
        collection("Gold Clock", 10, None, vec![building_entry("Gold Clock")]),
        binary(
            &players,
            "Monster Slayer Hero",
            10,
            |p| p.monster_hero,
            |p| {
                catalog
                    .monsters
                    .iter()
                    .map(|g| {
                        let killed: u64 = g
                            .keys
                            .iter()
                            .map(|k| u64::from(p.monster_kills.get(k).copied().unwrap_or_default()))
                            .sum();
                        let mut entry = Entry::new(
                            &g.name,
                            killed >= u64::from(g.target),
                            Some(format!("{killed}/{}", g.target)),
                        );
                        entry.sprite = g.keys.first().cloned().map(Sprite::Monster);
                        entry
                    })
                    .collect()
            },
        ),
        best(&players, "Great Friends", 11, |p| {
            catalog
                .friends
                .iter()
                .map(|g| {
                    let points = p.friendship.get(&g.name).copied().unwrap_or_default();
                    Entry::new(
                        &g.name,
                        points >= g.target,
                        Some(format!("{}/{} hearts", points / 250, g.target / 250)),
                    )
                    .with_sprite(Sprite::Villager(g.name.clone()))
                })
                .collect()
        }),
        skills(&players),
        binary(
            &players,
            "Stardrops",
            10,
            |p| p.mail.contains("gotMaxStamina") || stardrops(p).iter().all(|e| e.done),
            stardrops,
        ),
        best(&players, "Cooking recipes", 10, |p| {
            catalog.cooking.iter().map(|i| recipe(p, i, true)).collect()
        }),
        best(&players, "Crafting recipes", 10, |p| {
            catalog
                .crafting
                .iter()
                .map(|i| recipe(p, i, false))
                .collect()
        }),
        best(&players, "Fish caught", 10, |p| {
            catalog
                .fish
                .iter()
                .map(|i| i.entry(p.fish.contains(&i.id), None))
                .collect()
        }),
        Progress {
            fraction: found as f32 / 130.0,
            category: Category::new(
                "Golden Walnuts",
                5,
                None,
                catalog
                    .walnuts
                    .iter()
                    .map(|g| {
                        let claimed = world.collected_nut_tracker.string.contains(&g.id)
                            || (g.id == "Birdie" && host.mail.contains("gotBirdieReward"))
                            || (g.id == "GoldenCoconut" && world.golden_coconut_cracked);
                        let amount = walnuts
                            .get(&g.id)
                            .copied()
                            .unwrap_or(if claimed { g.target } else { 0 })
                            .min(g.target);
                        let detail = if amount < g.target && found == 130 {
                            "Covered by the farm’s walnut total".to_owned()
                        } else {
                            format!("{amount}/{}", g.target)
                        };
                        Entry::new(
                            &g.name,
                            amount >= g.target || found == 130,
                            Some(g.hint.as_ref().map_or_else(
                                || detail.clone(),
                                |hint| format!("{detail} · {hint}"),
                            )),
                        )
                    })
                    .collect(),
            )
            .with_count(format!("{found}/130")),
        },
        collection(
            "Achievements",
            0,
            Some(host),
            catalog
                .achievements
                .iter()
                .map(|a| {
                    Entry::new(
                        &a.name,
                        host.achievements.contains(&a.id),
                        Some(a.hint.clone()),
                    )
                })
                .collect(),
        ),
        collection(
            "Museum donations",
            0,
            None,
            catalog
                .museum
                .iter()
                .map(|i| {
                    i.entry(
                        donations.contains(&i.id) || donations.contains(&format!("(O){}", i.id)),
                        None,
                    )
                })
                .collect(),
        ),
        best(&players, "Secret Notes", 0, |p| {
            notes(p, "Secret Note", 0, 27)
        }),
        best(&players, "Journal Scraps", 0, |p| {
            notes(p, "Journal Scrap", 1000, 11)
        }),
        collection(
            "Island Upgrades",
            0,
            None,
            catalog
                .upgrades
                .iter()
                .map(|g| Entry::new(&g.name, host.mail.contains(&g.id), g.hint.clone()))
                .collect(),
        ),
    ];

    let base = groups
        .iter()
        .map(|g| g.fraction * f32::from(g.category.weight))
        .sum::<f32>()
        / 100.0;
    for group in &mut groups {
        group.category.progress = basis(group.fraction);
    }
    let score = (base + world.perfection_waivers as f32 * 0.01).min(1.0);
    Report {
        version: 1,
        score: basis(score),
        base_score: basis(base),
        // The bit patterns of these nonnegative floats preserve numeric order.
        rank: (score.to_bits(), base.min(1.0).to_bits()),
        waivers: world.perfection_waivers,
        catalog: "Stardew Valley 1.6",
        categories: groups.into_iter().map(|g| g.category).collect(),
    }
}

struct Progress {
    fraction: f32,
    category: Category,
}

fn collection(title: &str, weight: u8, player: Option<&Player>, entries: Vec<Entry>) -> Progress {
    let required = entries.iter().filter(|e| e.required);
    let fraction =
        required.clone().filter(|e| e.done).count() as f32 / required.count().max(1) as f32;
    Progress {
        fraction,
        category: Category::new(title, weight, player.map(|p| p.name.clone()), entries),
    }
}

fn best(
    players: &[Player],
    title: &str,
    weight: u8,
    entries: impl Fn(&Player) -> Vec<Entry>,
) -> Progress {
    let mut result = collection(title, weight, Some(&players[0]), entries(&players[0]));
    for player in &players[1..] {
        let contender = collection(title, weight, Some(player), entries(player));
        if contender.fraction > result.fraction {
            result = contender;
        }
    }
    result
}

fn binary(
    players: &[Player],
    title: &str,
    weight: u8,
    complete: impl Fn(&Player) -> bool,
    entries: impl Fn(&Player) -> Vec<Entry>,
) -> Progress {
    if let Some(player) = players.iter().find(|p| complete(p)) {
        let mut result = collection(title, weight, Some(player), entries(player));
        result.fraction = 1.0;
        return result;
    }
    let mut result = best(players, title, weight, entries);
    result.fraction = 0.0;
    result
}

fn basis(fraction: f32) -> u16 {
    (fraction * 10_000.0).clamp(0.0, 10_000.0) as u16
}

fn recipe(player: &Player, item: &Item, cooking: bool) -> Entry {
    let key = item.key.as_deref().unwrap_or(&item.name);
    let (known, made) = if cooking {
        let known = player.cooking.contains_key(key);
        let id = item_id(&item.id);
        (
            known,
            known
                .then(|| {
                    player
                        .cooked
                        .get(id)
                        .or_else(|| player.cooked.get(&format!("(O){id}")))
                })
                .flatten()
                .copied(),
        )
    } else {
        let count = player.crafting.get(key).copied();
        (count.is_some(), count.filter(|n| *n > 0))
    };
    let detail = if !known {
        Some("Recipe not learned".to_owned())
    } else {
        made.map(|count| format!("Made {count}"))
    };
    let mut entry = item.entry(made.is_some(), detail);
    entry.required = cooking || key != "Wedding Ring";
    entry
}

fn skills(players: &[Player]) -> Progress {
    let Some(player) = players.iter().rev().max_by_key(|p| p.level.min(25)) else {
        unreachable!()
    };
    let entries = [
        ("Farming", 24),
        ("Mining", 378),
        ("Foraging", 16),
        ("Fishing", 145),
        ("Combat", 769),
    ]
    .into_iter()
    .zip(player.skills)
    .map(|((name, sprite), level)| {
        Entry::new(name, level >= 10, Some(format!("Level {level}/10")))
            .with_sprite(Sprite::object(sprite))
    })
    .collect();
    Progress {
        fraction: player.level.min(25) as f32 / 25.0,
        category: Category::new("Farmer Level", 5, Some(player.name.clone()), entries)
            .with_count(format!("{}/25", player.level)),
    }
}

fn stardrops(player: &Player) -> Vec<Entry> {
    let full = player.mail.contains("gotMaxStamina");
    [
        ("Stardew Valley Fair", "CF_Fair"),
        ("All fish caught", "CF_Fish"),
        ("The Mines · Floor 100", "CF_Mines"),
        ("Krobus’s shop", "CF_Sewer"),
        ("Museum collection", "museumComplete"),
        ("Spouse or roommate", "CF_Spouse"),
        ("Secret Woods statue", "CF_Statue"),
    ]
    .into_iter()
    .map(|(name, mail)| {
        Entry::new(
            name,
            full || player.mail.contains(mail) || (mail == "CF_Mines" && player.stardrop_chest),
            None,
        )
    })
    .collect()
}

fn notes(player: &Player, label: &str, offset: i32, count: i32) -> Vec<Entry> {
    (1..=count)
        .map(|id| {
            Entry::new(
                &format!("{label} #{id}"),
                player.notes.contains(&(id + offset)),
                None,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_the_best_player_per_category_and_keeps_optional_crafts_separate() {
        let xml = r#"<SaveGame>
          <player><name>Host</name><UniqueMultiplayerID>1</UniqueMultiplayerID>
            <fishCaught><item><key><string>(O)145</string></key></item></fishCaught>
            <craftingRecipes><item><key><string>Wedding Ring</string></key><value><int>1</int></value></item></craftingRecipes>
          </player>
          <farmhands>
            <Farmer><name>Guest</name><UniqueMultiplayerID>2</UniqueMultiplayerID><isCustomized>true</isCustomized>
              <fishCaught><item><key><string>(O)147</string></key></item><item><key><int>148</int></key></item></fishCaught>
              <cookingRecipes><item><key><string>Fried Egg</string></key></item></cookingRecipes>
              <recipesCooked><item><key><string>194</string></key><value><int>2</int></value></item></recipesCooked>
            </Farmer>
            <Farmer><name>Cabin placeholder</name><UniqueMultiplayerID>3</UniqueMultiplayerID><isCustomized>false</isCustomized>
              <hasCompletedAllMonsterSlayerQuests>true</hasCompletedAllMonsterSlayerQuests>
            </Farmer>
          </farmhands>
          <locations><GameLocation><buildings>
            <Building><buildingType>Earth Obelisk</buildingType></Building>
            <Building><buildingType>Earth Obelisk</buildingType></Building>
            <Building><buildingType>Gold Clock</buildingType><daysOfConstructionLeft>1</daysOfConstructionLeft></Building>
          </buildings></GameLocation></locations>
          <goldenWalnutsFound>4</goldenWalnutsFound>
          <collectedNutTracker><string>Buried_IslandNorth_19_39</string></collectedNutTracker>
          <limitedNutDrops><item><key><string>IslandFishing</string></key><value><int>3</int></value></item></limitedNutDrops>
        </SaveGame>"#;
        let primary = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(primary.path(), xml).unwrap();
        let report = read(primary.path()).unwrap();
        let category = |title| report.categories.iter().find(|c| c.title == title).unwrap();

        assert_eq!(
            report
                .categories
                .iter()
                .map(|c| u32::from(c.weight))
                .sum::<u32>(),
            100
        );
        assert_eq!(category("Obelisks").count, "1/4");
        assert_eq!(category("Gold Clock").progress, 0);
        assert_eq!(category("Monster Slayer Hero").progress, 0);
        assert_eq!(category("Fish caught").count, "2/72");
        assert_eq!(category("Fish caught").farmer.as_deref(), Some("Guest"));
        assert_eq!(category("Cooking recipes").count, "1/81");
        assert_eq!(category("Crafting recipes").count, "0/149");
        assert!(
            category("Crafting recipes")
                .entries
                .iter()
                .any(|e| e.name == "Wedding Ring" && e.done && !e.required)
        );
        assert_eq!(category("Golden Walnuts").count, "4/130");
        assert!(category("Golden Walnuts").entries.iter().any(|e| e.done));
        assert_eq!(category("Achievements").count, "0/39");
        assert_eq!(category("Museum donations").count, "0/95");
    }
}
