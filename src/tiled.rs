use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use flate2::bufread::{GzDecoder, ZlibDecoder};
use serde::Deserialize;

const TILE_ID: u32 = 0x0fff_ffff;
const MAX_LAYER_TILES: usize = 1024 * 1024;
const MAX_MAP_BYTES: u64 = 32 * 1024 * 1024;
const MAX_ANIMATION_FRAMES: u64 = 4096;
const MAX_TBIN_BYTES: usize = 128 * 1024 * 1024;

#[derive(Deserialize)]
enum Document {
    #[serde(rename = "map")]
    Map(Tmx),
}

#[derive(Deserialize)]
struct Tmx {
    #[serde(rename = "@orientation")]
    orientation: String,
    #[serde(default, rename = "@infinite")]
    infinite: u8,
    #[serde(rename = "@tilewidth")]
    tile_width: i32,
    #[serde(rename = "@tileheight")]
    tile_height: i32,
    #[serde(default, rename = "$value")]
    elements: Vec<MapElement>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum MapElement {
    Properties(Properties),
    Tileset(Tileset),
    Layer(Layer),
    Objectgroup(ObjectGroup),
    Group,
    Imagelayer,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Tileset {
    #[serde(rename = "@firstgid")]
    first: u32,
    #[serde(rename = "@source")]
    source: Option<String>,
    #[serde(rename = "@name")]
    name: Option<String>,
    #[serde(default, rename = "@tilewidth")]
    tile_width: i32,
    #[serde(default, rename = "@tileheight")]
    tile_height: i32,
    #[serde(default, rename = "@columns")]
    columns: i32,
    #[serde(default, rename = "@tilecount")]
    count: i32,
    #[serde(default, rename = "@margin")]
    margin: i32,
    #[serde(default, rename = "@spacing")]
    spacing: i32,
    image: Option<Image>,
    #[serde(default)]
    properties: Properties,
    #[serde(default, rename = "tile")]
    tiles: Vec<Tile>,
}

#[derive(Deserialize)]
struct Image {
    #[serde(rename = "@source")]
    source: String,
}

#[derive(Deserialize)]
struct Tile {
    #[serde(rename = "@id")]
    id: i32,
    #[serde(default)]
    properties: Properties,
    animation: Option<Animation>,
}

#[derive(Deserialize)]
struct Animation {
    #[serde(default, rename = "frame")]
    frames: Vec<Frame>,
}

#[derive(Deserialize)]
struct Frame {
    #[serde(rename = "@tileid")]
    tile: i32,
    #[serde(rename = "@duration")]
    duration: i32,
}

#[derive(Deserialize)]
struct Layer {
    #[serde(rename = "@name")]
    name: String,
    #[serde(rename = "@width")]
    width: usize,
    #[serde(rename = "@height")]
    height: usize,
    #[serde(default)]
    properties: Properties,
    data: LayerData,
}

#[derive(Deserialize)]
struct LayerData {
    #[serde(rename = "@encoding")]
    encoding: String,
    #[serde(rename = "@compression")]
    compression: Option<String>,
    #[serde(default, rename = "$text")]
    contents: String,
}

#[derive(Deserialize)]
struct ObjectGroup {
    #[serde(rename = "@name")]
    name: String,
    #[serde(default, rename = "object")]
    objects: Vec<TileObject>,
}

#[derive(Deserialize)]
struct TileObject {
    #[serde(rename = "@name")]
    name: Option<String>,
    #[serde(rename = "@x")]
    x: i32,
    #[serde(rename = "@y")]
    y: i32,
    #[serde(rename = "@width")]
    width: i32,
    #[serde(rename = "@height")]
    height: i32,
    #[serde(default)]
    properties: Properties,
}

#[derive(Default, Deserialize)]
struct Properties {
    #[serde(default, rename = "property")]
    entries: Vec<Property>,
}

#[derive(Deserialize)]
struct Property {
    #[serde(rename = "@name")]
    key: String,
    #[serde(rename = "@type")]
    kind: Option<String>,
    #[serde(rename = "@value")]
    attribute: Option<String>,
    #[serde(default, rename = "$text")]
    text: String,
}

impl Property {
    fn value(&self) -> Result<Value<'_>> {
        let value = self.attribute.as_deref().unwrap_or(&self.text);
        Ok(match self.kind.as_deref() {
            Some("bool") if value.trim().eq_ignore_ascii_case("true") => Value::Bool(true),
            Some("bool") if value.trim().eq_ignore_ascii_case("false") => Value::Bool(false),
            Some("bool") => bail!("invalid boolean property {}", self.key),
            Some("int") => Value::Int(value.trim().parse()?),
            Some("float") => Value::Float(value.trim().parse()?),
            _ => Value::String(value),
        })
    }
}

#[derive(Clone, Copy)]
enum Value<'a> {
    Bool(bool),
    Int(i32),
    Float(f32),
    String(&'a str),
}

type AttributeTable<'a> = BTreeMap<Cow<'a, str>, Value<'a>>;

pub(crate) fn compile(path: &Path) -> Result<Vec<u8>> {
    Ok(cached_compile(path, None)?.0)
}

pub(crate) fn cached_compile(path: &Path, cache: Option<&Path>) -> Result<(Vec<u8>, bool)> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_MAP_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_MAP_BYTES,
        "TMX document is too large"
    );
    let name = path
        .file_stem()
        .and_then(|name| name.to_str())
        .context("TMX file name must use UTF-8")?;
    let slot = cache.map(|cache| {
        let mut digest = Sha256::new();
        digest.update(name.as_bytes());
        digest.update([0]);
        digest.update(&bytes);
        cache.join(format!("{:x}.tbin", digest.finalize()))
    });
    if let Some(slot) = &slot
        && let Ok(compiled) = std::fs::read(slot)
        && compiled.starts_with(b"tBIN10")
    {
        return Ok((compiled, true));
    }
    let text = match bytes.as_slice() {
        [0xff, 0xfe, rest @ ..] | [0xfe, 0xff, rest @ ..] => {
            ensure!(rest.len() % 2 == 0, "truncated UTF-16 map");
            let little_endian = bytes[0] == 0xff;
            let values = rest
                .chunks_exact(2)
                .map(|pair| {
                    let pair = [pair[0], pair[1]];
                    if little_endian {
                        u16::from_le_bytes(pair)
                    } else {
                        u16::from_be_bytes(pair)
                    }
                })
                .collect::<Vec<_>>();
            Cow::Owned(String::from_utf16(&values)?)
        }
        bytes => Cow::Borrowed(std::str::from_utf8(bytes)?),
    };
    let compiled = encode(&text, name)?;
    if let Some(slot) = &slot {
        let mut temporary = tempfile::NamedTempFile::new_in(slot.parent().expect("cache parent"))?;
        temporary.write_all(&compiled)?;
        temporary.persist(slot)?;
    }
    Ok((compiled, false))
}

fn encode(xml: &str, id: &str) -> Result<Vec<u8>> {
    ensure!(
        !xml.contains("<!DOCTYPE"),
        "TMX document type declarations are unsupported"
    );
    let Document::Map(map) = quick_xml::de::from_str(xml)?;
    ensure!(
        map.orientation == "orthogonal" && map.infinite == 0,
        "expected a finite orthogonal TMX map"
    );
    let mut sheets = Vec::new();
    let mut layers = Vec::new();
    let mut groups = Vec::new();
    let mut attributes = AttributeTable::new();
    for element in &map.elements {
        match element {
            MapElement::Properties(properties) => insert_properties(&mut attributes, properties)?,
            MapElement::Tileset(sheet) => sheets.push(sheet),
            MapElement::Layer(layer) => layers.push(layer),
            MapElement::Objectgroup(group) => groups.push(group),
            MapElement::Group | MapElement::Imagelayer => {
                bail!("expected a TMX map with tile layers")
            }
            MapElement::Other => {}
        }
    }
    // The game's tBIN reader applies the display zoom when it builds xTile layers.
    let tile_size = (map.tile_width, map.tile_height);
    ensure!(
        tile_size.0 > 0 && tile_size.1 > 0,
        "invalid TMX tile dimensions"
    );
    let names = layers
        .iter()
        .map(|layer| &layer.name)
        .collect::<HashSet<_>>();
    ensure!(names.len() == layers.len(), "duplicate TMX layer names");
    ensure!(
        groups
            .iter()
            .all(|group| group.objects.is_empty() || names.contains(&group.name)),
        "object layer has no corresponding tile layer"
    );

    let mut output = Writer(b"tBIN10".to_vec());
    output.component(id)?;
    output.properties(&attributes)?;
    output.count(sheets.len())?;
    let mut by_gid = Vec::with_capacity(sheets.len());
    let original_names = sheets
        .iter()
        .filter_map(|sheet| sheet.name.as_deref())
        .collect::<HashSet<_>>();
    let mut used_names = HashSet::new();
    for sheet in sheets {
        let name = sheet.name.as_deref().context("missing tileset name")?;
        // Unlike the XML format, tBIN identifies sheets by name instead of a numeric ID.
        let name = if used_names.insert(name.to_owned()) {
            Cow::Borrowed(name)
        } else {
            let mut unique = format!("{name}#{}", sheet.first);
            while original_names.contains(unique.as_str()) || !used_names.insert(unique.clone()) {
                unique.push('#');
            }
            Cow::Owned(unique)
        };
        by_gid.push(write_sheet(&mut output, sheet, name)?);
    }
    by_gid.sort_unstable_by_key(|sheet| sheet.first);
    ensure!(
        by_gid.windows(2).all(|pair| pair[0].first < pair[1].first),
        "duplicate TMX tileset IDs"
    );
    output.count(layers.len())?;
    for layer in layers {
        write_layer(&mut output, layer, &by_gid, &groups, tile_size)?;
    }
    Ok(output.0)
}

struct Sheet<'a> {
    name: Cow<'a, str>,
    first: u32,
    count: u32,
    animations: BTreeMap<u32, TbinAnimation<'a>>,
}

struct TbinAnimation<'a> {
    frames: &'a [Frame],
    interval: i32,
    count: usize,
}

impl<'a> TbinAnimation<'a> {
    fn new(frames: &'a [Frame], tile_count: i32) -> Result<Self> {
        ensure!(!frames.is_empty(), "empty TMX animation");
        ensure!(
            frames
                .iter()
                .all(|frame| frame.duration > 0 && (0..tile_count).contains(&frame.tile)),
            "invalid TMX animation frame"
        );
        // tBIN stores a single interval. Repeating each frame preserves its TMX duration.
        let interval = frames.iter().fold(0, |mut a, frame| {
            let mut b = frame.duration;
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a
        });
        let count = frames
            .iter()
            .map(|frame| (frame.duration / interval) as u64)
            .sum::<u64>();
        ensure!(
            count <= MAX_ANIMATION_FRAMES,
            "too many tBIN animation frames"
        );
        Ok(Self {
            frames,
            interval,
            count: count as usize,
        })
    }

    fn write(&self, output: &mut Writer, sheet: &str, props: &AttributeTable<'_>) -> Result<()> {
        // A static frame without properties occupies ten bytes in tBIN.
        ensure!(
            output.0.len() + self.count * 10 <= MAX_TBIN_BYTES,
            "tBIN animation exceeds the map size limit"
        );
        output.byte(b'A');
        output.integer(self.interval);
        output.count(self.count)?;
        output.select_sheet(sheet)?;
        let frame_props = AttributeTable::new();
        for frame in self.frames {
            for _ in 0..(frame.duration / self.interval) {
                output.static_tile(frame.tile, &frame_props)?;
            }
        }
        output.properties(props)
    }
}

fn write_sheet<'a>(
    output: &mut Writer,
    sheet: &'a Tileset,
    name: Cow<'a, str>,
) -> Result<Sheet<'a>> {
    ensure!(sheet.source.is_none(), "expected an inline TMX tileset");
    let image = sheet.image.as_ref().context("missing tileset image")?;
    ensure!(
        sheet.count > 0 && sheet.columns > 0 && sheet.tile_width > 0 && sheet.tile_height > 0,
        "invalid TMX tileset dimensions"
    );
    ensure!(
        (1..=TILE_ID).contains(&sheet.first),
        "invalid first TMX tile ID"
    );
    let mut attributes = AttributeTable::new();
    insert_properties(&mut attributes, &sheet.properties)?;
    let mut animations = BTreeMap::new();
    for tile in &sheet.tiles {
        ensure!(
            (0..sheet.count).contains(&tile.id),
            "invalid tile ID {}",
            tile.id
        );
        for property in &tile.properties.entries {
            let key = format!("@TileIndex@{}@{}", tile.id, property.key);
            attributes.insert(Cow::Owned(key), property.value()?);
        }
        if let Some(animation) = &tile.animation {
            let animation = TbinAnimation::new(&animation.frames, sheet.count)?;
            ensure!(
                animations.insert(tile.id as u32, animation).is_none(),
                "duplicate TMX animation for tile {}",
                tile.id
            );
        }
    }
    output.component(&name)?;
    output.string(&image.source)?;
    output.size(sheet.columns, (sheet.count - 1) / sheet.columns + 1);
    output.size(sheet.tile_width, sheet.tile_height);
    output.size(sheet.margin, sheet.margin);
    output.size(sheet.spacing, sheet.spacing);
    output.properties(&attributes)?;
    Ok(Sheet {
        name,
        first: sheet.first,
        count: sheet.count as u32,
        animations,
    })
}

fn write_layer(
    output: &mut Writer,
    layer: &Layer,
    sheets: &[Sheet<'_>],
    groups: &[&ObjectGroup],
    tile_size: (i32, i32),
) -> Result<()> {
    let count = layer
        .width
        .checked_mul(layer.height)
        .filter(|count| (1..=MAX_LAYER_TILES).contains(count))
        .context("invalid TMX tile layer size")?;
    let ids = layer.data.decode(count)?;
    let mut objects = BTreeMap::<usize, AttributeTable<'_>>::new();
    let (width, height) = tile_size;
    for object in groups
        .iter()
        .filter(|group| group.name == layer.name)
        .flat_map(|group| &group.objects)
    {
        ensure!(
            object.name.as_deref() == Some("TileData"),
            "expected Stardew TileData"
        );
        ensure!(
            object.x % width == 0
                && object.y % height == 0
                && object.width > 0
                && object.height > 0
                && object.width % width == 0
                && object.height % height == 0,
            "TileData must cover whole cells aligned to the tile grid"
        );
        let (x, y) = (object.x / width, object.y / height);
        let right = x
            .saturating_add(object.width / width)
            .min(layer.width as i32);
        let bottom = y
            .saturating_add(object.height / height)
            .min(layer.height as i32);
        // The reference reader skips annotations left behind when a tile is deleted.
        let mut properties = AttributeTable::new();
        insert_properties(&mut properties, &object.properties)?;
        for row in y.max(0)..bottom {
            for column in x.max(0)..right {
                let cell = row as usize * layer.width + column as usize;
                if ids[cell] != 0 {
                    objects
                        .entry(cell)
                        .or_default()
                        .extend(properties.iter().map(|(key, value)| (key.clone(), *value)));
                }
            }
        }
    }
    output.string(&layer.name)?;
    // The TMX visibility flag is an editor setting in Stardew's reference maps.
    output.byte(1);
    output.string("")?;
    output.size(layer.width as i32, layer.height as i32);
    output.size(tile_size.0, tile_size.1);
    let mut attributes = AttributeTable::new();
    insert_properties(&mut attributes, &layer.properties)?;
    output.properties(&attributes)?;
    let mut current: Option<&Sheet<'_>> = None;
    let mut empty = 0i32;
    for (cell, gid) in ids.into_iter().enumerate() {
        if gid == 0 {
            empty += 1;
        } else {
            output.empty_tiles(&mut empty);
            let id = gid & TILE_ID;
            let pos = sheets.partition_point(|sheet| sheet.first <= id);
            let sheet = pos
                .checked_sub(1)
                .map(|index| &sheets[index])
                .with_context(|| format!("unknown TMX tile ID {id}"))?;
            let index = id - sheet.first;
            ensure!(
                index < sheet.count,
                "tile ID {id} is outside {}",
                sheet.name
            );
            if current.is_none_or(|last| last.first != sheet.first) {
                output.select_sheet(&sheet.name)?;
                current = Some(sheet);
            }
            let (rotation, flip) = [
                (0, 0),
                (90, 2),
                (0, 2),
                (-90, 0),
                (0, 1),
                (90, 0),
                (180, 0),
                (-90, 2),
            ][(gid >> 29) as usize];
            let mut props = objects.remove(&cell).unwrap_or_default();
            if rotation != 0 {
                props
                    .entry(Cow::Borrowed("@Rotation"))
                    .or_insert(Value::Int(rotation));
            }
            if flip != 0 {
                props
                    .entry(Cow::Borrowed("@Flip"))
                    .or_insert(Value::Int(flip));
            }
            if let Some(animation) = sheet.animations.get(&index) {
                animation.write(output, &sheet.name, &props)?;
            } else {
                output.static_tile(index as i32, &props)?;
            }
        }
        if (cell + 1) % layer.width == 0 {
            output.empty_tiles(&mut empty);
        }
    }
    Ok(())
}

impl LayerData {
    fn decode(&self, count: usize) -> Result<Vec<u32>> {
        if self.encoding == "csv" {
            let ids = self
                .contents
                .split(',')
                .map(|value| value.trim().parse())
                .collect::<Result<Vec<_>, _>>()?;
            ensure!(
                ids.len() == count,
                "TMX CSV size does not match the layer dimensions"
            );
            return Ok(ids);
        }
        ensure!(self.encoding == "base64", "unsupported TMX layer encoding");
        let encoded = self
            .contents
            .bytes()
            .filter(|byte| !byte.is_ascii_whitespace())
            .collect::<Vec<_>>();
        let raw = STANDARD.decode(encoded)?;
        let expected = count * size_of::<u32>();
        let uncompressed = match self.compression.as_deref() {
            None => raw,
            Some("gzip") => decompress(GzDecoder::new(raw.as_slice()), expected)?,
            Some("zlib") => decompress(ZlibDecoder::new(raw.as_slice()), expected)?,
            Some(other) => bail!("unsupported TMX layer compression {other}"),
        };
        ensure!(
            uncompressed.len() == expected,
            "TMX tile data size does not match the layer dimensions"
        );
        Ok(uncompressed
            .chunks_exact(4)
            .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
            .collect())
    }
}

fn decompress(decoder: impl Read, expected: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(expected);
    decoder.take(expected as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn insert_properties<'a>(
    attributes: &mut AttributeTable<'a>,
    properties: &'a Properties,
) -> Result<()> {
    for property in &properties.entries {
        attributes.insert(Cow::Borrowed(&property.key), property.value()?);
    }
    Ok(())
}

// xTile's runtime tBIN10 stream, including row-local runs of empty tiles.
struct Writer(Vec<u8>);

impl Writer {
    fn byte(&mut self, value: u8) {
        self.0.push(value);
    }

    fn integer(&mut self, value: i32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn count(&mut self, count: usize) -> Result<()> {
        self.integer(i32::try_from(count)?);
        Ok(())
    }

    fn string(&mut self, value: &str) -> Result<()> {
        self.count(value.len())?;
        self.0.extend_from_slice(value.as_bytes());
        Ok(())
    }

    fn size(&mut self, width: i32, height: i32) {
        self.integer(width);
        self.integer(height);
    }

    fn component(&mut self, name: &str) -> Result<()> {
        self.string(name)?;
        self.string("")
    }

    fn properties(&mut self, values: &AttributeTable<'_>) -> Result<()> {
        self.count(values.len())?;
        for (key, value) in values {
            self.string(key)?;
            match value {
                Value::Bool(value) => self.0.extend_from_slice(&[0, u8::from(*value)]),
                Value::Int(value) => {
                    self.byte(1);
                    self.integer(*value);
                }
                Value::Float(value) => {
                    self.byte(2);
                    self.0.extend_from_slice(&value.to_le_bytes());
                }
                Value::String(value) => {
                    self.byte(3);
                    self.string(value)?;
                }
            }
        }
        Ok(())
    }

    fn empty_tiles(&mut self, count: &mut i32) {
        if *count > 0 {
            self.byte(b'N');
            self.integer(std::mem::take(count));
        }
    }

    fn select_sheet(&mut self, name: &str) -> Result<()> {
        self.byte(b'T');
        self.string(name)
    }

    fn static_tile(&mut self, index: i32, props: &AttributeTable<'_>) -> Result<()> {
        self.byte(b'S');
        self.integer(index);
        self.byte(0); // Alpha blend.
        self.properties(props)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn writes_unscaled_layer_sizes_and_row_local_empty_runs() {
        let map = r#"<map orientation="orthogonal" tilewidth="16" tileheight="32">
            <layer name="Back" width="2" height="2" visible="0"><data encoding="csv">0,0,0,0</data></layer>
        </map>"#;
        let encoded = encode(map, "Map").unwrap();
        assert_eq!(&encoded[..13], b"tBIN10\x03\0\0\0Map");
        let mut layer = Writer(Vec::new());
        layer.string("Back").unwrap();
        layer.byte(1);
        layer.string("").unwrap();
        layer.size(2, 2);
        layer.size(16, 32);
        layer.integer(0);
        layer.0.extend_from_slice(b"N\x02\0\0\0N\x02\0\0\0");
        assert!(encoded.ends_with(&layer.0));
    }

    #[test]
    fn preserves_unequal_animation_durations_in_tbin() {
        let map = r#"<map orientation="orthogonal" tilewidth="16" tileheight="16">
            <tileset firstgid="1" name="Water" tilewidth="16" tileheight="16" columns="2" tilecount="2">
                <image source="Water.png"/>
                <tile id="0"><animation><frame tileid="0" duration="200"/><frame tileid="1" duration="500"/></animation></tile>
            </tileset>
            <layer name="Back" width="1" height="1"><data encoding="csv">1</data></layer>
        </map>"#;
        let encoded = encode(map, "Swamp").unwrap();
        let mut tile = Writer(Vec::new());
        tile.byte(b'A');
        tile.integer(100);
        tile.integer(7);
        tile.select_sheet("Water").unwrap();
        for index in [0, 0, 1, 1, 1, 1, 1] {
            tile.static_tile(index, &AttributeTable::new()).unwrap();
        }
        tile.integer(0);
        assert!(encoded.ends_with(&tile.0));
    }

    #[test]
    fn applies_tile_data_rectangles_to_occupied_cells() {
        let map = r#"<map orientation="orthogonal" tilewidth="16" tileheight="16">
            <tileset firstgid="1" name="Soil" tilewidth="16" tileheight="16" columns="1" tilecount="1">
                <image source="Soil.png"/>
            </tileset>
            <layer name="Back" width="3" height="1"><data encoding="csv">1,0,1</data></layer>
            <objectgroup name="Back">
                <object name="TileData" x="0" y="0" width="48" height="16">
                    <properties><property name="Type" value="Dirt"/></properties>
                </object>
                <object name="TileData" x="32" y="0" width="16" height="16">
                    <properties><property name="Type" value="Stone"/></properties>
                </object>
            </objectgroup>
        </map>"#;
        let encoded = encode(map, "Swamp").unwrap();
        let mut tiles = Writer(Vec::new());
        tiles.select_sheet("Soil").unwrap();
        let soil = |value| AttributeTable::from([(Cow::Borrowed("Type"), Value::String(value))]);
        tiles.static_tile(0, &soil("Dirt")).unwrap();
        tiles.empty_tiles(&mut 1);
        tiles.static_tile(0, &soil("Stone")).unwrap();
        assert!(encoded.ends_with(&tiles.0));
    }

    #[test]
    fn limits_expanded_layer_data_to_its_declared_size() {
        let mut writer = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        writer.write_all(&[0; 128]).unwrap();
        let layer = LayerData {
            encoding: "base64".into(),
            compression: Some("zlib".into()),
            contents: STANDARD.encode(writer.finish().unwrap()),
        };
        assert!(layer.decode(1).is_err());
        assert_eq!(layer.decode(32).unwrap(), vec![0; 32]);
    }
}
