use std::collections::BTreeSet;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::display_name;

const SAVE_LIMIT: u64 = 128 * 1024 * 1024;
const FARMHAND_LIMIT: usize = 32;

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Household {
    partner: Option<Partner>,
    farmhands: Vec<String>,
}

#[derive(Clone, PartialEq, Serialize)]
struct Partner {
    name: String,
    roommate: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct World {
    player: Farmer,
    farmhands: Farmhands,
    locations: Locations,
    farmer_friendships: PlayerRelationships,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Farmer {
    name: String,
    #[serde(rename = "UniqueMultiplayerID")]
    id: Option<i64>,
    spouse: Option<String>,
    friendship_data: NpcRelationships,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Farmhands {
    #[serde(rename = "Farmer")]
    entries: Vec<Farmer>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Locations {
    #[serde(rename = "GameLocation")]
    entries: Vec<Location>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Location {
    buildings: Buildings,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Buildings {
    #[serde(rename = "Building")]
    entries: Vec<Building>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Building {
    indoors: Cabin,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Cabin {
    farmhand: Option<Farmer>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct NpcRelationships {
    #[serde(rename = "item")]
    entries: Vec<NpcRelationship>,
}

#[derive(Deserialize)]
struct NpcRelationship {
    key: NpcKey,
    value: FriendshipValue,
}

#[derive(Deserialize)]
struct NpcKey {
    string: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PlayerRelationships {
    #[serde(rename = "item")]
    entries: Vec<PlayerRelationship>,
}

#[derive(Deserialize)]
struct PlayerRelationship {
    key: PlayerKey,
    value: FriendshipValue,
}

#[derive(Deserialize)]
struct PlayerKey {
    #[serde(rename = "FarmerPair")]
    pair: PlayerPair,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PlayerPair {
    farmer1: i64,
    farmer2: i64,
}

#[derive(Deserialize)]
struct FriendshipValue {
    #[serde(rename = "Friendship")]
    data: Friendship,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Friendship {
    status: String,
    roommate_marriage: bool,
}

impl Friendship {
    fn partner(&self, name: &str) -> Option<Partner> {
        let name = display_name(name);
        (self.status == "Married" && !name.is_empty()).then_some(Partner {
            name,
            roommate: self.roommate_marriage,
        })
    }
}

pub(super) fn read(primary: &Path) -> Option<Household> {
    let file = File::open(primary).ok()?;
    if file.metadata().ok()?.len() > SAVE_LIMIT {
        return None;
    }
    let data: World = quick_xml::de::from_reader(BufReader::new(file.take(SAVE_LIMIT + 1))).ok()?;
    Some(household(data))
}

fn household(world: World) -> Household {
    let mut identities = BTreeSet::new();
    let cabins = world
        .locations
        .entries
        .into_iter()
        .flat_map(|location| location.buildings.entries)
        .filter_map(|building| building.indoors.farmhand);
    let host = world.player.id.filter(|id| *id != 0);
    let farmhands: Vec<_> = world
        .farmhands
        .entries
        .into_iter()
        .chain(cabins)
        .filter_map(|farmer| {
            let name = display_name(&farmer.name);
            let id = farmer.id.filter(|id| *id != 0);
            if name.is_empty() || id.is_some_and(|id| Some(id) == host) {
                return None;
            }
            let identity = id.map_or_else(|| format!("name:{name}"), |id| id.to_string());
            identities.insert(identity).then_some((id, name))
        })
        .take(FARMHAND_LIMIT)
        .collect();

    let npc = world
        .player
        .friendship_data
        .entries
        .iter()
        .find_map(|friendship| friendship.value.data.partner(&friendship.key.string));
    let partner = npc
        .or_else(|| {
            let host = host?;
            world
                .farmer_friendships
                .entries
                .iter()
                .find_map(|friendship| {
                    let pair = &friendship.key.pair;
                    let other = if pair.farmer1 == host {
                        pair.farmer2
                    } else if pair.farmer2 == host {
                        pair.farmer1
                    } else {
                        return None;
                    };
                    let (_, name) = farmhands.iter().find(|(id, _)| *id == Some(other))?;
                    friendship.value.data.partner(name)
                })
        })
        .or_else(|| {
            let name = display_name(world.player.spouse.as_deref()?);
            (!name.is_empty() && !name.ends_with("_engaged")).then_some(Partner {
                roommate: name == "Krobus",
                name,
            })
        });

    Household {
        partner,
        farmhands: farmhands.into_iter().map(|(_, name)| name).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_named_farmhands_and_the_hosts_current_marriage() {
        let xml = r#"<SaveGame>
            <player><name>Host</name><UniqueMultiplayerID>1</UniqueMultiplayerID>
              <friendshipData><item><key><string>Leah</string></key><value><Friendship><Status>Engaged</Status></Friendship></value></item></friendshipData>
            </player>
            <farmhands><Farmer><name>Fern</name><UniqueMultiplayerID>2</UniqueMultiplayerID></Farmer><Farmer><name /></Farmer></farmhands>
            <locations><GameLocation><buildings><Building><indoors><farmhand><name>Fern</name><UniqueMultiplayerID>2</UniqueMultiplayerID></farmhand></indoors></Building>
              <Building><indoors><farmhand><name>Rowan</name><UniqueMultiplayerID>3</UniqueMultiplayerID></farmhand></indoors></Building></buildings></GameLocation></locations>
            <farmerFriendships><item><key><FarmerPair><Farmer1>3</Farmer1><Farmer2>1</Farmer2></FarmerPair></key><value><Friendship><Status>Married</Status></Friendship></value></item></farmerFriendships>
          </SaveGame>"#;
        let result = household(quick_xml::de::from_str(xml).unwrap());
        assert_eq!(result.farmhands, ["Fern", "Rowan"]);
        assert_eq!(result.partner.unwrap().name, "Rowan");

        let married_npc = xml.replace(
            "<Status>Engaged</Status>",
            "<Status>Married</Status><RoommateMarriage>true</RoommateMarriage>",
        );
        let result = household(quick_xml::de::from_str(&married_npc).unwrap());
        assert!(
            result
                .partner
                .is_some_and(|partner| partner.name == "Leah" && partner.roommate)
        );
    }
}
