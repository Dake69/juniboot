use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::assets::farmer_portrait::{self, ItemIcons, ItemSheet};

mod offline;
pub(super) use offline::read;

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
    version: u8,
    score: u16,
    base_score: u16,
    #[serde(skip)]
    rank: (u32, u32),
    waivers: u32,
    catalog: &'static str,
    categories: Vec<Category>,
}

impl Report {
    pub(super) fn rank(&self) -> (u32, u32) {
        self.rank
    }

    pub(super) fn with_icons(&self, icons: &ItemIcons, content: Option<&Path>) -> Self {
        let mut report = self.clone();
        let mut images: BTreeMap<Sprite, Option<String>> = BTreeMap::new();
        let mut render = |sprite: &Sprite| {
            images
                .entry(sprite.clone())
                .or_insert_with(|| match sprite {
                    Sprite::Item(sheet, index) => icons.render(*sheet, *index),
                    Sprite::Villager(name) => farmer_portrait::render_npc(content?, name).ok(),
                    Sprite::Building(name) => farmer_portrait::render_building(content?, name).ok(),
                    Sprite::Monster(name) => {
                        let tile = if name == "Pepper Rex" { 32 } else { 16 };
                        farmer_portrait::render_monster(content?, name, tile).ok()
                    }
                })
                .clone()
        };
        for category in &mut report.categories {
            for entry in &mut category.entries {
                entry.icon = entry.sprite.as_ref().and_then(&mut render);
            }
            let representative = match category.title.as_str() {
                "Produce & forage shipped" => Sprite::object(24),
                "Great Friends" => Sprite::object(458),
                "Farmer Level" => Sprite::object(262),
                "Stardrops" => Sprite::object(434),
                "Cooking recipes" => Sprite::object(194),
                "Crafting recipes" => Sprite::Item(ItemSheet::Craftables, 130),
                "Fish caught" => Sprite::object(145),
                "Golden Walnuts" => Sprite::object(73),
                "Achievements" => Sprite::object(373),
                "Museum donations" => Sprite::object(74),
                "Secret Notes" => Sprite::object(79),
                "Journal Scraps" => Sprite::object(842),
                "Island Upgrades" => Sprite::object(886),
                _ => {
                    category.icon = category.entries.iter().find_map(|entry| entry.icon.clone());
                    continue;
                }
            };
            category.icon = render(&representative);
        }
        report
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Sprite {
    Item(ItemSheet, usize),
    Villager(String),
    Building(&'static str),
    Monster(String),
}

impl Sprite {
    fn object(index: usize) -> Self {
        Self::Item(ItemSheet::Objects, index)
    }
}

#[derive(Clone, PartialEq, Serialize)]
struct Category {
    title: String,
    weight: u8,
    progress: u16,
    farmer: Option<String>,
    count: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    entries: Vec<Entry>,
}

impl Category {
    fn new(title: &str, weight: u8, farmer: Option<String>, entries: Vec<Entry>) -> Self {
        let required = entries.iter().filter(|entry| entry.required);
        let count = format!(
            "{}/{}",
            required.clone().filter(|entry| entry.done).count(),
            required.count()
        );
        Self {
            title: title.to_owned(),
            weight,
            progress: 0,
            farmer,
            count,
            icon: None,
            entries,
        }
    }

    fn with_count(mut self, count: String) -> Self {
        self.count = count;
        self
    }
}

#[derive(Clone, PartialEq, Serialize)]
struct Entry {
    name: String,
    done: bool,
    detail: Option<String>,
    required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    #[serde(skip)]
    sprite: Option<Sprite>,
}

impl Entry {
    fn new(name: &str, done: bool, detail: Option<String>) -> Self {
        Self {
            name: name.to_owned(),
            done,
            detail,
            required: true,
            icon: None,
            sprite: None,
        }
    }

    fn with_sprite(mut self, sprite: Sprite) -> Self {
        self.sprite = Some(sprite);
        self
    }
}
