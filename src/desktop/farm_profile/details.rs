use std::collections::BTreeSet;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Rgb, display_name, male_sprite};
use crate::assets::farmer_portrait::{self, Appearance};

const SAVE_LIMIT: u64 = 128 * 1024 * 1024;
const FARMHAND_LIMIT: usize = 32;
const PET_LIMIT: usize = 32;

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Household {
    partner: Option<Partner>,
    farmhands: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) residents: Vec<Resident>,
}

#[derive(Clone, PartialEq, Serialize)]
struct Partner {
    name: String,
    roommate: bool,
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Resident {
    name: String,
    role: ResidentRole,
    #[serde(skip_serializing_if = "Option::is_none")]
    portrait_png: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum ResidentRole {
    Farmhand,
    PlayerSpouse,
    PlayerRoommate,
    Spouse,
    Roommate,
    Pet,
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
    is_male: Option<bool>,
    gender: Option<String>,
    #[serde(rename = "Gender")]
    gender_display: Option<String>,
    hair: i32,
    skin: i32,
    hairstyle_color: Option<Rgb>,
    new_eye_color: Option<Rgb>,
}

impl Farmer {
    fn portrait(&self, content: &Path) -> Option<String> {
        farmer_portrait::render(
            content,
            &Appearance {
                is_male: male_sprite(
                    self.is_male,
                    self.gender.as_deref(),
                    self.gender_display.as_deref(),
                )?,
                hair: self.hair,
                skin: self.skin,
                hair_color: self.hairstyle_color.as_ref().map(Into::into),
                eye_color: self.new_eye_color.as_ref().map(Into::into),
            },
        )
        .ok()
    }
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
    characters: Characters,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Characters {
    #[serde(rename = "NPC")]
    entries: Vec<SavedCharacter>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SavedCharacter {
    #[serde(rename = "@type")]
    kind: String,
    name: String,
    guid: String,
    pet_type: String,
    which_breed: String,
}

impl SavedCharacter {
    fn pet_species(&self) -> Option<&str> {
        match self.kind.as_str() {
            "Pet" => Some(&self.pet_type),
            "Dog" | "Cat" | "Turtle" => Some(&self.kind),
            _ => None,
        }
    }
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

pub(super) fn read(primary: &Path, content: Option<&Path>) -> Option<Household> {
    let file = File::open(primary).ok()?;
    if file.metadata().ok()?.len() > SAVE_LIMIT {
        return None;
    }
    let data: World = quick_xml::de::from_reader(BufReader::new(file.take(SAVE_LIMIT + 1))).ok()?;
    Some(household(data, content))
}

fn household(world: World, content: Option<&Path>) -> Household {
    let mut identities = BTreeSet::new();
    let cabins = world
        .locations
        .entries
        .iter()
        .flat_map(|location| &location.buildings.entries)
        .filter_map(|building| building.indoors.farmhand.as_ref());
    let host = world.player.id.filter(|id| *id != 0);
    let farmhands: Vec<_> = world
        .farmhands
        .entries
        .iter()
        .chain(cabins)
        .filter_map(|farmer| {
            let name = display_name(&farmer.name);
            let id = farmer.id.filter(|id| *id != 0);
            if name.is_empty() || id.is_some_and(|id| Some(id) == host) {
                return None;
            }
            let identity = id.map_or_else(|| format!("name:{name}"), |id| id.to_string());
            identities.insert(identity).then_some((id, name, farmer))
        })
        .take(FARMHAND_LIMIT)
        .collect();

    let npc = world
        .player
        .friendship_data
        .entries
        .iter()
        .find_map(|friendship| friendship.value.data.partner(&friendship.key.string));
    let (partner_id, partner) = npc
        .map(|partner| (None, partner))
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
                    let (_, name, _) = farmhands.iter().find(|(id, _, _)| *id == Some(other))?;
                    friendship
                        .value
                        .data
                        .partner(name)
                        .map(|partner| (Some(other), partner))
                })
        })
        .or_else(|| {
            let name = display_name(world.player.spouse.as_deref()?);
            (!name.is_empty() && !name.ends_with("_engaged")).then_some((
                None,
                Partner {
                    roommate: name == "Krobus",
                    name,
                },
            ))
        })
        .map_or((None, None), |(id, partner)| (id, Some(partner)));

    let mut residents: Vec<_> = farmhands
        .iter()
        .map(|(id, name, farmer)| Resident {
            name: name.clone(),
            role: if id.is_some() && *id == partner_id {
                if partner.as_ref().is_some_and(|partner| partner.roommate) {
                    ResidentRole::PlayerRoommate
                } else {
                    ResidentRole::PlayerSpouse
                }
            } else {
                ResidentRole::Farmhand
            },
            portrait_png: content.and_then(|content| farmer.portrait(content)),
        })
        .collect();
    if let Some(partner) = partner.as_ref().filter(|_| partner_id.is_none()) {
        residents.push(Resident {
            name: partner.name.clone(),
            role: if partner.roommate {
                ResidentRole::Roommate
            } else {
                ResidentRole::Spouse
            },
            portrait_png: content
                .and_then(|content| farmer_portrait::render_npc(content, &partner.name).ok()),
        });
    }

    let mut pets = BTreeSet::new();
    residents.extend(
        world
            .locations
            .entries
            .iter()
            .flat_map(|location| &location.characters.entries)
            .filter_map(|character| {
                let species = character.pet_species()?;
                let name = display_name(&character.name);
                if name.is_empty() || (!character.guid.is_empty() && !pets.insert(&character.guid))
                {
                    return None;
                }
                Some((character, species, name))
            })
            .take(PET_LIMIT)
            .map(|(character, species, name)| Resident {
                name,
                role: ResidentRole::Pet,
                portrait_png: content.and_then(|content| {
                    farmer_portrait::render_pet(content, species, &character.which_breed).ok()
                }),
            }),
    );

    Household {
        partner,
        farmhands: farmhands.into_iter().map(|(_, name, _)| name).collect(),
        residents,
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
        let result = household(quick_xml::de::from_str(xml).unwrap(), None);
        assert_eq!(result.farmhands, ["Fern", "Rowan"]);
        assert_eq!(result.partner.unwrap().name, "Rowan");
        assert!(matches!(
            result.residents[1].role,
            ResidentRole::PlayerSpouse
        ));

        let married_npc = xml.replace(
            "<Status>Engaged</Status>",
            "<Status>Married</Status><RoommateMarriage>true</RoommateMarriage>",
        );
        let result = household(quick_xml::de::from_str(&married_npc).unwrap(), None);
        assert!(
            result
                .partner
                .is_some_and(|partner| partner.name == "Leah" && partner.roommate)
        );
    }

    #[test]
    fn identifies_the_player_spouse_by_id_and_reads_current_and_legacy_pets() {
        let xml = r#"<SaveGame xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
          <player><UniqueMultiplayerID>1</UniqueMultiplayerID></player>
          <farmhands>
            <Farmer><name>Robin</name><UniqueMultiplayerID>2</UniqueMultiplayerID>
              <isMale xsi:nil="true"/><Gender>Female</Gender><gender>Female</gender>
            </Farmer>
            <Farmer><name>Robin</name><UniqueMultiplayerID>3</UniqueMultiplayerID></Farmer>
          </farmhands>
          <farmerFriendships><item>
            <key><FarmerPair><Farmer1>3</Farmer1><Farmer2>1</Farmer2></FarmerPair></key>
            <value><Friendship><Status>Married</Status></Friendship></value>
          </item></farmerFriendships>
          <locations><GameLocation><characters>
            <NPC><name>Leah</name></NPC>
            <NPC xsi:type="Pet"><name>Hazel</name><guid>same-pet</guid><petType>Dog</petType><whichBreed>3</whichBreed></NPC>
            <NPC xsi:type="Pet"><name>Hazel</name><guid>same-pet</guid><petType>Dog</petType><whichBreed>3</whichBreed></NPC>
            <NPC xsi:type="Cat"><name>Birch</name><whichBreed>1</whichBreed></NPC>
          </characters></GameLocation></locations>
        </SaveGame>"#;
        let world: World = quick_xml::de::from_str(xml).unwrap();
        let farmer = &world.farmhands.entries[0];
        assert_eq!(
            male_sprite(
                farmer.is_male,
                farmer.gender.as_deref(),
                farmer.gender_display.as_deref()
            ),
            Some(false)
        );
        let data = household(world, None);
        let residents = serde_json::to_value(data).unwrap();
        assert_eq!(
            residents["residents"],
            serde_json::json!([
                {"name": "Robin", "role": "farmhand"},
                {"name": "Robin", "role": "playerSpouse"},
                {"name": "Hazel", "role": "pet"},
                {"name": "Birch", "role": "pet"},
            ])
        );
    }
}
