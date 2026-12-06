use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result, ensure};
use lzxd::{Lzxd, WindowSize};
use sha2::{Digest, Sha256};

use crate::mods::{PlannedMod, TextureReplacement};

const MAGIC: &[u8] = b"JNBX0001";
const MAX_FILE: usize = 64 * 1024 * 1024;
const MAX_PACK: usize = 128 * 1024 * 1024;
const MAX_PIXELS: u64 = 4096 * 4096;
const READER: &str = "Microsoft.Xna.Framework.Content.Texture2DReader";

#[derive(Default)]
pub(crate) struct PreparedAssets {
    pub bundle: Option<PathBuf>,
    pub errors: BTreeMap<String, String>,
}

pub(crate) fn prepare(
    game: &Path,
    output: &Path,
    cache: Option<&Path>,
    mods: &[PlannedMod],
) -> Result<PreparedAssets> {
    if mods.iter().all(|package| package.textures.is_empty()) {
        return Ok(PreparedAssets::default());
    }
    let start = Instant::now();

    let content = content_directory(game);
    let path = output.join("textures.jbp");
    let mut writer = BufWriter::new(File::create(&path)?);
    writer.write_all(MAGIC)?;

    let mut result = PreparedAssets::default();
    let mut written = MAGIC.len();
    let mut count = 0;
    let mut cache_hits = 0;
    for package in mods.iter().filter(|package| !package.textures.is_empty()) {
        let compiled = (|| {
            let content = content
                .as_deref()
                .context("Stardew Content directory is missing")?;
            let mut size = written;
            let mut entries = Vec::new();
            for texture in &package.textures {
                let (xnb, cached) = prepare_texture(content, &package.id, texture, cache)
                    .with_context(|| format!("texture {}", texture.target))?;
                size += 8 + package.id.len() + texture.target.len() + xnb.len();
                ensure!(size <= MAX_PACK, "compiled profile textures exceed 128 MiB");
                ensure!(package.id.len() <= u16::MAX as usize, "mod ID is too long");
                entries.push((texture, xnb, cached));
            }
            Ok::<_, anyhow::Error>((entries, size))
        })();
        let (entries, size) = match compiled {
            Ok(compiled) => compiled,
            Err(error) => {
                let message = format!("{error:#}");
                eprintln!("[Juniboot Assets] Skipped {}: {message}", package.id);
                result.errors.insert(package.id.clone(), message);
                continue;
            }
        };
        for (texture, xnb, cached) in entries {
            writer.write_all(&(package.id.len() as u16).to_le_bytes())?;
            writer.write_all(&(texture.target.len() as u16).to_le_bytes())?;
            writer.write_all(&(xnb.len() as u32).to_le_bytes())?;
            writer.write_all(package.id.as_bytes())?;
            writer.write_all(texture.target.as_bytes())?;
            writer.write_all(&xnb)?;
            count += 1;
            cache_hits += usize::from(cached);
        }
        written = size;
    }
    writer.flush()?;
    if count > 0 {
        eprintln!(
            "[Juniboot Assets] Prepared {count} textures, {cache_hits} cache hits, {written} bytes in {:.2} ms",
            start.elapsed().as_secs_f64() * 1000.0
        );
        result.bundle = Some(path);
    }
    Ok(result)
}

pub(crate) fn content_directory(game: &Path) -> Option<PathBuf> {
    [game.join("Content"), game.join("../Resources/Content")]
        .into_iter()
        .find_map(|path| path.canonicalize().ok().filter(|path| path.is_dir()))
}

pub(crate) fn bake_into(
    game: &Path,
    snapshot: &Path,
    cache: Option<&Path>,
    mods: &[PlannedMod],
) -> Result<usize> {
    if mods.iter().all(|package| package.textures.is_empty()) {
        return Ok(0);
    }

    let content = content_directory(game).context("Stardew Content directory is missing")?;
    let destination =
        content_directory(snapshot).context("snapshot Content directory is missing")?;
    let mut owners = BTreeMap::new();
    for package in mods {
        for texture in &package.textures {
            let (xnb, _) = prepare_texture(&content, &package.id, texture, cache)
                .with_context(|| format!("{} texture {}", package.id, texture.target))?;
            let path = destination
                .join(format!("{}.xnb", texture.target))
                .canonicalize()?;
            ensure!(
                path.starts_with(&destination),
                "texture target leaves the snapshot"
            );
            let mut file = tempfile::NamedTempFile::new_in(
                path.parent().context("missing texture directory")?,
            )?;
            file.write_all(&xnb)?;
            file.persist(&path)?;
            if let Some(previous) = owners.insert(texture.target.to_ascii_lowercase(), &package.id)
            {
                eprintln!(
                    "[Juniboot Bake] {}: {} overrides {previous}",
                    texture.target, package.id
                );
            }
        }
    }
    Ok(owners.len())
}

fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let file = File::open(path)?;
    ensure!(file.metadata()?.len() <= limit as u64, "file is too large");
    let mut data = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut data)?;
    ensure!(data.len() <= limit, "file is too large");
    Ok(data)
}

fn prepare_texture(
    content: &Path,
    owner: &str,
    texture: &TextureReplacement,
    cache: Option<&Path>,
) -> Result<(Vec<u8>, bool)> {
    let original = content
        .join(format!("{}.xnb", texture.target))
        .canonicalize()?;
    ensure!(
        original.starts_with(content) && original.is_file(),
        "invalid base game asset"
    );
    let original = read_bounded(&original, MAX_FILE)?;
    let png = read_bounded(&texture.png, MAX_FILE)?;

    let mut digest = Sha256::new();
    digest.update(MAGIC);
    digest.update(Sha256::digest(&original));
    digest.update(Sha256::digest(&png));
    let fingerprint = digest.finalize();
    let cache_file = cache.map(|path| {
        let mut key = Sha256::new();
        key.update(owner.to_ascii_lowercase());
        key.update(b"\0");
        key.update(texture.target.to_ascii_lowercase());
        let key = key.finalize();
        path.join(format!("{key:x}.xnb-cache"))
    });
    if let Some(path) = &cache_file
        && let Ok(mut file) = File::open(path)
    {
        let mut stored = [0; 32];
        if file.read_exact(&mut stored).is_ok() && stored[..] == fingerprint[..] {
            let mut data = Vec::new();
            if file
                .take(MAX_FILE as u64 + 257)
                .read_to_end(&mut data)
                .is_ok()
                && data.len() <= MAX_FILE + 256
                && valid_header(&data)
                && data[5] == 0
            {
                return Ok((data, true));
            }
        }
    }

    let expected = texture_dimensions(&original)?;
    let xnb = compile_png(&png, expected)?;
    if let Some(path) = cache_file {
        let write_cache = || -> Result<()> {
            let root = path.parent().context("missing texture cache directory")?;
            fs::create_dir_all(root)?;
            let mut file = tempfile::NamedTempFile::new_in(root)?;
            file.write_all(&fingerprint)?;
            file.write_all(&xnb)?;
            file.persist(&path)?;
            Ok(())
        };
        if let Err(error) = write_cache() {
            eprintln!(
                "[Juniboot Assets] Could not update cache for {}: {error:#}",
                texture.target
            );
        }
    }
    Ok((xnb, false))
}

fn valid_header(data: &[u8]) -> bool {
    data.len() >= 10
        && &data[..3] == b"XNB"
        && matches!(data[4], 4 | 5)
        && u32::from_le_bytes(data[6..10].try_into().unwrap()) as usize == data.len()
}

fn xnb_body(data: &[u8], header_only: bool) -> Result<Cow<'_, [u8]>> {
    ensure!(valid_header(data), "base asset has an invalid XNB header");
    if data[5] & 0x80 == 0 {
        ensure!(data[5] & 0x40 == 0, "LZ4 base XNB assets are unsupported");
        return Ok(Cow::Borrowed(&data[10..]));
    }

    let length = data.get(10..14).context("incomplete LZX header")?;
    let length = u32::from_le_bytes(length.try_into()?) as usize;
    ensure!((1..=MAX_FILE).contains(&length), "invalid LZX output size");
    let mut input = &data[14..];
    let mut decoder = Lzxd::new(WindowSize::KB64);
    let mut decoded = Vec::with_capacity(if header_only {
        length.min(32768)
    } else {
        length
    });
    while decoded.len() < length {
        let frame_size = if input.first() == Some(&0xff) {
            let header = input.get(1..3).context("incomplete LZX frame size")?;
            input = &input[3..];
            u16::from_be_bytes(header.try_into()?) as usize
        } else {
            32768
        };
        let size = input.get(..2).context("incomplete LZX block header")?;
        let size = u16::from_be_bytes(size.try_into()?) as usize;
        input = &input[2..];
        ensure!(
            (1..=32768.min(length - decoded.len())).contains(&frame_size) && size > 0,
            "invalid LZX frame size"
        );
        let frame = input.get(..size).context("incomplete LZX block")?;
        let bytes = decoder
            .decompress_next(frame, frame_size)
            .map_err(|error| anyhow::anyhow!("could not decode an XNB LZX frame: {error:?}"))?;
        ensure!(bytes.len() == frame_size, "unexpected XNB LZX output size");
        decoded.extend_from_slice(bytes);
        input = &input[size..];
        if header_only {
            break;
        }
    }
    Ok(Cow::Owned(decoded))
}

fn xnb_root(body: &[u8]) -> Result<(&[u8], Cursor<&[u8]>)> {
    let mut reader = Cursor::new(body);
    let count = read_7bit(&mut reader)?;
    ensure!((1..=64).contains(&count), "invalid XNB reader table");
    let mut readers = Vec::with_capacity(count);
    for _ in 0..count {
        let len = read_7bit(&mut reader)?;
        let start = reader.position() as usize;
        let end = start
            .checked_add(len)
            .context("invalid XNB reader length")?;
        readers.push(body.get(start..end).context("incomplete XNB reader")?);
        reader.set_position((end + 4) as u64);
    }
    let shared = read_7bit(&mut reader)?;
    let root = read_7bit(&mut reader)?;
    ensure!(
        shared == 0 && root > 0,
        "XNB asset requires shared resources or has no root"
    );
    let kind = *readers.get(root - 1).context("invalid XNB root reader")?;
    Ok((kind, reader))
}

fn texture_raw(body: &[u8]) -> Result<(u32, u32, u32, Cursor<&[u8]>)> {
    let (kind, mut reader) = xnb_root(body)?;
    ensure!(
        kind == READER.as_bytes()
            || kind
                .strip_prefix(READER.as_bytes())
                .is_some_and(|rest| rest.starts_with(b",")),
        "base asset is not a standalone Texture2D"
    );
    let mut header = [0; 12];
    reader.read_exact(&mut header)?;
    Ok((
        u32::from_le_bytes(header[..4].try_into().unwrap()),
        u32::from_le_bytes(header[4..8].try_into().unwrap()),
        u32::from_le_bytes(header[8..12].try_into().unwrap()),
        reader,
    ))
}

fn texture_dimensions(data: &[u8]) -> Result<(u32, u32)> {
    let body = xnb_body(data, true)?;
    let (_, width, height, _) = texture_raw(&body)?;
    Ok((width, height))
}

#[cfg(feature = "desktop")]
pub(crate) mod farmer_portrait;

fn read_7bit(reader: &mut impl Read) -> Result<usize> {
    let mut value = 0usize;
    for shift in (0..35).step_by(7) {
        let mut byte = [0];
        reader.read_exact(&mut byte)?;
        ensure!(
            shift != 28 || byte[0] <= 15,
            "invalid XNB variable-length integer"
        );
        value |= usize::from(byte[0] & 127) << shift;
        if byte[0] & 128 == 0 {
            return Ok(value);
        }
    }
    anyhow::bail!("invalid XNB variable-length integer")
}

fn decode_png(data: &[u8], expected: Option<(u32, u32)>) -> Result<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new_with_limits(
        BufReader::new(Cursor::new(data)),
        png::Limits { bytes: MAX_FILE },
    );
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut decoder = decoder.read_info()?;
    let info = decoder.info();
    let (width, height) = (info.width, info.height);
    if let Some((expected_width, expected_height)) = expected {
        ensure!(
            (width, height) == (expected_width, expected_height),
            "PNG is {width}×{height}, expected {expected_width}×{expected_height}"
        );
    }
    ensure!(
        u64::from(width) * u64::from(height) <= MAX_PIXELS,
        "texture exceeds 16 megapixels"
    );
    ensure!(info.animation_control.is_none(), "expected a static PNG");
    let mut image = vec![
        0;
        decoder
            .output_buffer_size()
            .context("PNG dimensions overflow")?
    ];
    let image_info = decoder.next_frame(&mut image)?;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    let channels = image_info.color_type.samples();
    for pixel in image[..image_info.buffer_size()].chunks_exact(channels) {
        let [red, green, blue, alpha] = match pixel {
            [gray] => [*gray, *gray, *gray, 255],
            [gray, alpha] => [*gray, *gray, *gray, *alpha],
            [red, green, blue] => [*red, *green, *blue, 255],
            [red, green, blue, alpha] => [*red, *green, *blue, *alpha],
            _ => anyhow::bail!("unsupported PNG color format"),
        };
        let premultiply = |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
        pixels.extend_from_slice(&[
            premultiply(red),
            premultiply(green),
            premultiply(blue),
            alpha,
        ]);
    }
    Ok((width, height, pixels))
}

pub(crate) fn prepare_package_texture(source: &Path) -> Result<Vec<u8>> {
    encode_package_texture(&read_bounded(source, MAX_FILE)?)
}

pub(crate) fn validate_package_texture(source: &Path) -> Result<()> {
    decode_png(&read_bounded(source, MAX_FILE)?, None).map(|_| ())
}

pub(crate) fn cached_package_texture(
    source: &Path,
    cache: Option<&Path>,
) -> Result<(Vec<u8>, bool)> {
    let png = read_bounded(source, MAX_FILE)?;
    let Some(cache) = cache else {
        return Ok((encode_package_texture(&png)?, false));
    };
    let slot = cache.join(format!("{:x}.rgba.deflate", Sha256::digest(&png)));
    if let Ok(bytes) = read_bounded(&slot, MAX_FILE + 256)
        && bytes.len() >= 12
        && bytes.starts_with(b"JBRG")
    {
        return Ok((bytes, true));
    }
    let bytes = encode_package_texture(&png)?;
    let mut temporary = tempfile::NamedTempFile::new_in(cache)?;
    temporary.write_all(&bytes)?;
    temporary.persist(slot)?;
    Ok((bytes, false))
}

fn encode_package_texture(png: &[u8]) -> Result<Vec<u8>> {
    let (width, height, pixels) = decode_png(png, None)?;
    // Store tightly packed premultiplied RGBA so runtime never uploads a patch to read it back.
    let mut output = Vec::new();
    output.extend_from_slice(b"JBRG");
    output.extend_from_slice(&width.to_le_bytes());
    output.extend_from_slice(&height.to_le_bytes());
    let mut encoder = flate2::write::DeflateEncoder::new(output, flate2::Compression::fast());
    encoder.write_all(&pixels)?;
    Ok(encoder.finish()?)
}

fn compile_png(data: &[u8], expected: (u32, u32)) -> Result<Vec<u8>> {
    let (width, height, pixels) = decode_png(data, Some(expected))?;
    let pixel_bytes = width * height * 4;
    let mut output = Vec::with_capacity(pixel_bytes as usize + 128);
    output.extend_from_slice(b"XNBw\x05\x00\x00\x00\x00\x00\x01");
    let reader = format!("{READER}, MonoGame.Framework");
    output.push(reader.len() as u8);
    output.extend_from_slice(reader.as_bytes());
    output.extend_from_slice(&0u32.to_le_bytes()); // Reader version.
    output.extend_from_slice(&[0, 1]); // No shared resources and the first reader owns the root.
    for value in [0, width, height, 1, pixel_bytes] {
        output.extend_from_slice(&value.to_le_bytes());
    }
    output.extend_from_slice(&pixels);
    let length = output.len() as u32;
    output[6..10].copy_from_slice(&length.to_le_bytes());
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(pixel: [u8; 4]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&pixel)
            .unwrap();
        bytes
    }

    #[test]
    fn xnb_keeps_dimensions_and_premultiplies_alpha() {
        let png = png([200, 100, 50, 128]);
        let compiled = compile_png(&png, (1, 1)).unwrap();
        assert_eq!(texture_dimensions(&compiled).unwrap(), (1, 1));
        assert_eq!(&compiled[compiled.len() - 4..], &[100, 50, 25, 128]);
        assert!(compile_png(&png, (2, 1)).is_err());
    }

    #[test]
    fn cache_tracks_the_replacement_bytes_and_the_original_asset() {
        let root = tempfile::tempdir().unwrap();
        let content = root.path().join("Content");
        let original = content.join("Portraits/Test.xnb");
        fs::create_dir_all(original.parent().unwrap()).unwrap();
        let png_path = root.path().join("image.png");
        let pixels = png([1, 2, 3, 255]);
        fs::write(&png_path, &pixels).unwrap();
        fs::write(&original, compile_png(&pixels, (1, 1)).unwrap()).unwrap();
        let texture = TextureReplacement {
            target: "Portraits/Test".into(),
            png: png_path.clone(),
        };
        let content = content.canonicalize().unwrap();
        let cache = root.path().join("cache");
        let prepare = || prepare_texture(&content, "Test.Mod", &texture, Some(&cache)).unwrap();

        assert!(!prepare().1);
        assert!(prepare().1);
        fs::write(&png_path, png([4, 5, 6, 255])).unwrap();
        let (changed, hit) = prepare();
        assert!(!hit);
        assert!(changed.ends_with(&[4, 5, 6, 255]));
        fs::write(&original, &changed).unwrap();
        assert!(!prepare().1);
    }
}
