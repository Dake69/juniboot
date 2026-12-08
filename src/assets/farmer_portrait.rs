use std::io::{Cursor, Read};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};

use super::{MAX_FILE, MAX_PIXELS, read_7bit, texture_raw, xnb_body, xnb_root};

const SIZE: usize = 16;
const FARMER_TEXTURES: &str = "Characters/Farmer";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Appearance {
    pub is_male: bool,
    pub skin: i32,
    pub hair: i32,
    pub hair_color: Option<[u8; 3]>,
    pub eye_color: Option<[u8; 3]>,
}

struct Texture {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

impl Texture {
    fn open(content: &Path, name: &str) -> Result<Self> {
        let data = read_asset(content, name)?;
        let body = xnb_body(&data, false)?;
        let (format, width, height, mut reader) = texture_raw(&body)?;
        let pixels = u64::from(width) * u64::from(height);
        ensure!(
            format == 0 && (1..=MAX_PIXELS).contains(&pixels),
            "unsupported farmer texture"
        );
        ensure!(read_u32(&mut reader)? > 0, "texture has no mip levels");
        ensure!(
            u64::from(read_u32(&mut reader)?) == pixels * 4,
            "incomplete farmer texture"
        );
        let mut rgba = Vec::with_capacity(pixels as usize);
        let offset = reader.position() as usize;
        let source = body
            .get(offset..offset + pixels as usize * 4)
            .context("incomplete RGBA texture")?;
        rgba.extend(
            source
                .chunks_exact(4)
                .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]]),
        );
        Ok(Self {
            width: width as usize,
            height: height as usize,
            pixels: rgba,
        })
    }

    fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        if x < self.width && y < self.height {
            self.pixels[y * self.width + x]
        } else {
            [0; 4]
        }
    }
}

pub(crate) struct ItemIcons {
    objects: Option<Texture>,
    expanded: Option<Texture>,
    craftables: Option<Texture>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum ItemSheet {
    Objects,
    Expanded,
    Craftables,
}

impl ItemIcons {
    pub(crate) fn open(content: &Path) -> Self {
        Self {
            objects: Texture::open(content, "Maps/springobjects").ok(),
            expanded: Texture::open(content, "TileSheets/Objects_2").ok(),
            craftables: Texture::open(content, "TileSheets/Craftables").ok(),
        }
    }

    pub(crate) fn render(&self, sheet: ItemSheet, index: usize) -> Option<String> {
        let (sheet, size) = match sheet {
            ItemSheet::Objects => (self.objects.as_ref()?, 16),
            ItemSheet::Expanded => (self.expanded.as_ref()?, 16),
            ItemSheet::Craftables => (self.craftables.as_ref()?, 32),
        };
        let tiles_per_row = sheet.width / 16;
        if tiles_per_row == 0 || index / tiles_per_row >= sheet.height / size {
            return None;
        }
        let left = index % tiles_per_row * 16;
        let top = index / tiles_per_row * size;
        let mut pixels = vec![[0; 4]; size * size];
        for y in 0..size {
            for x in 0..16 {
                pixels[y * size + x + (size - 16) / 2] = sheet.pixel(left + x, top + y);
            }
        }
        encode_portrait(&mut pixels, size).ok()
    }
}

fn read_asset(content: &Path, name: &str) -> Result<Vec<u8>> {
    let file = std::fs::File::open(content.join(format!("{name}.xnb")))?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_FILE,
        "portrait asset exceeds the XNB size limit"
    );
    Ok(bytes)
}

fn read_u32(reader: &mut impl Read) -> Result<u32> {
    let mut bytes = [0; 4];
    reader.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

struct HairTile {
    sheet: String,
    x: usize,
    y: usize,
    bald: bool,
}

fn hairstyle(content: &Path, target: i32) -> Result<Option<HairTile>> {
    let data = read_asset(content, "Data/HairData")?;
    let body = xnb_body(&data, false)?;
    let (kind, mut reader) = xnb_root(&body)?;
    ensure!(
        kind.starts_with(b"Microsoft.Xna.Framework.Content.DictionaryReader"),
        "unsupported HairData asset"
    );
    let count = read_u32(&mut reader)?;
    ensure!(count <= 8192, "too many hairstyles");
    for _ in 0..count {
        let id = read_u32(&mut reader)? as i32;
        if read_7bit(&mut reader)? == 0 {
            continue;
        }
        let data = read_xnb_string(&mut reader)?;
        if id != target {
            continue;
        }
        let mut fields = data.split('/');
        let sheet = fields.next().context("missing hairstyle sheet")?;
        ensure!(
            !sheet.is_empty()
                && sheet
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')),
            "unsupported hairstyle texture name"
        );
        let x = fields
            .next()
            .context("missing hairstyle column")?
            .parse::<u16>()?;
        let y = fields
            .next()
            .context("missing hairstyle row")?
            .parse::<u16>()?;
        let bald = fields
            .nth(2)
            .is_some_and(|field| field.eq_ignore_ascii_case("true"));
        return Ok(Some(HairTile {
            sheet: sheet.to_owned(),
            x: usize::from(x) * 16,
            y: usize::from(y) * 16,
            bald,
        }));
    }
    Ok(None)
}

fn read_xnb_string<'a>(reader: &mut Cursor<&'a [u8]>) -> Result<&'a str> {
    let size = read_7bit(reader)?;
    let start = reader.position() as usize;
    let end = start
        .checked_add(size)
        .context("invalid XNB string length")?;
    let bytes = reader
        .get_ref()
        .get(start..end)
        .context("incomplete XNB string")?;
    reader.set_position(end as u64);
    Ok(std::str::from_utf8(bytes)?)
}

pub(crate) fn render(content: &Path, appearance: &Appearance) -> Result<String> {
    let hair = hairstyle(content, appearance.hair).unwrap_or(None);
    let base_name = match (
        appearance.is_male,
        hair.as_ref().is_some_and(|tile| tile.bald),
    ) {
        (true, false) => "farmer_base",
        (true, true) => "farmer_base_bald",
        (false, false) => "farmer_girl_base",
        (false, true) => "farmer_girl_base_bald",
    };
    let base = Texture::open(content, &format!("{FARMER_TEXTURES}/{base_name}"))?;
    let tones = Texture::open(content, "Characters/Farmer/skinColors")?;
    ensure!(
        tones.width == 3 && base.pixels.len() > 277,
        "unsupported farmer palette"
    );
    let skin = match usize::try_from(appearance.skin) {
        Ok(index) if index < tones.height => index,
        Ok(_) => 0,
        Err(_) => tones.height - 1,
    };
    let mut palette = [([0; 4], [0; 4]); 5];
    for (column, entry) in palette[..3].iter_mut().enumerate() {
        *entry = (base.pixels[260 + column], tones.pixel(column, skin));
    }
    if let Some([r, g, b]) = appearance.eye_color {
        let dark = [
            r.saturating_sub(75),
            g.saturating_sub(75),
            b.saturating_sub(85),
            255,
        ];
        let light = if dark[..3] == [r, g, b] {
            [r, g, b.saturating_add(10), 255]
        } else {
            [r, g, b, 255]
        };
        palette[3] = (base.pixels[276], light);
        palette[4] = (base.pixels[277], dark);
    }

    let mut image = [[0; 4]; SIZE * SIZE];
    for y in 0..if appearance.is_male { 15 } else { 16 } {
        for x in 0..SIZE {
            let pixel = base.pixel(x, y);
            image[y * SIZE + x] = palette
                .iter()
                .find(|(old, _)| *old == pixel)
                .map_or(pixel, |(_, new)| *new);
        }
    }
    if appearance.hair >= 0 {
        let texture = Texture::open(
            content,
            &format!(
                "{FARMER_TEXTURES}/{}",
                hair.as_ref().map_or("hairstyles", |tile| &tile.sheet)
            ),
        )?;
        let index = appearance.hair as usize * SIZE;
        let position = hair.as_ref().map_or(
            (index % texture.width, index / texture.width * 96),
            |tile| (tile.x, tile.y),
        );
        let offset = match (appearance.is_male, appearance.hair >= 16) {
            (true, true) => 0,
            (false, false) => 2,
            _ => 1,
        };
        let tint = appearance.hair_color.unwrap_or([255; 3]);
        for y in 0..15.min(SIZE - offset) {
            for x in 0..SIZE {
                let mut hair = texture.pixel(position.0 + x, position.1 + y);
                for channel in 0..3 {
                    hair[channel] = multiply(hair[channel], tint[channel]);
                }
                let pixel = &mut image[(y + offset) * SIZE + x];
                for channel in 0..4 {
                    pixel[channel] =
                        hair[channel].saturating_add(multiply(pixel[channel], 255 - hair[3]));
                }
            }
        }
    }
    encode_portrait(&mut image, SIZE)
}

pub(crate) fn render_npc(content: &Path, name: &str) -> Result<String> {
    ensure!(
        !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b' ' | b'_' | b'-')),
        "unsupported character portrait name"
    );
    render_tile(content, &format!("Portraits/{name}"), 64, 32)
}

pub(crate) fn render_pet(content: &Path, species: &str, breed: &str) -> Result<String> {
    let species = match species {
        "Cat" => "cat",
        "Dog" => "dog",
        "Turtle" => "turtle",
        _ => anyhow::bail!("unsupported pet species"),
    };
    let suffix = match breed {
        "" | "0" => "",
        "1" | "2" | "3" | "4" | "5" => breed,
        _ => anyhow::bail!("unsupported pet breed"),
    };
    render_tile(content, &format!("Animals/{species}{suffix}"), 32, 32)
}

pub(crate) fn render_monster(content: &Path, name: &str, tile: usize) -> Result<String> {
    render_tile(content, &format!("Characters/Monsters/{name}"), tile, tile)
}

pub(crate) fn render_building(content: &Path, name: &str) -> Result<String> {
    let texture = Texture::open(content, &format!("Buildings/{name}"))?;
    let size = 32;
    let extent = texture.width.max(texture.height);
    ensure!(extent > 0, "empty building texture");
    let width = (texture.width * size / extent).max(1);
    let height = (texture.height * size / extent).max(1);
    let mut image = vec![[0; 4]; size * size];
    for y in 0..height {
        for x in 0..width {
            let position = (y + (size - height) / 2) * size + x + (size - width) / 2;
            image[position] = texture.pixel(x * texture.width / width, y * texture.height / height);
        }
    }
    encode_portrait(&mut image, size)
}

fn render_tile(content: &Path, asset: &str, tile: usize, size: usize) -> Result<String> {
    let texture = Texture::open(content, asset)?;
    ensure!(
        texture.width >= tile && texture.height >= tile,
        "incomplete portrait tile"
    );
    let mut image = Vec::with_capacity(size * size);
    for y in 0..size {
        for x in 0..size {
            image.push(texture.pixel(x * tile / size, y * tile / size));
        }
    }
    encode_portrait(&mut image, size)
}

fn encode_portrait(image: &mut [[u8; 4]], size: usize) -> Result<String> {
    for pixel in image.iter_mut() {
        if (1..255).contains(&pixel[3]) {
            let alpha = u16::from(pixel[3]);
            for channel in &mut pixel[..3] {
                *channel = (u16::from(*channel) * 255 / alpha).min(255) as u8;
            }
        }
    }

    let mut bytes = Vec::new();
    let mut png = png::Encoder::new(&mut bytes, size as u32, size as u32);
    png.set_color(png::ColorType::Rgba);
    let rgba: Vec<_> = image.iter().flatten().copied().collect();
    png.write_header()?.write_image_data(&rgba)?;
    Ok(STANDARD.encode(bytes))
}

fn multiply(a: u8, b: u8) -> u8 {
    ((u16::from(a) * u16::from(b) + 127) / 255) as u8
}
