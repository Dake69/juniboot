use std::fs::File;
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};

pub(crate) const ABI: u32 = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target(pub(crate) &'static str);

impl Target {
    pub(crate) fn parse(value: &str) -> Result<Self> {
        [
            "x86_64-apple-darwin",
            "aarch64-apple-darwin",
            "x86_64-pc-windows-msvc",
            "aarch64-pc-windows-msvc",
            "x86_64-unknown-linux-gnu",
            "aarch64-unknown-linux-gnu",
        ]
        .into_iter()
        .find(|&target| target == value)
        .map(Self)
        .with_context(|| format!("unsupported Rust mod target {value}"))
    }

    pub(crate) fn extension(self) -> &'static str {
        if self.0.ends_with("darwin") {
            "dylib"
        } else if self.0.ends_with("msvc") {
            "dll"
        } else {
            "so"
        }
    }

    pub(crate) fn game(game_dir: &Path) -> Result<Self> {
        let path = game_dir.join(crate::launch::GAME_EXE);
        let targets = inspect(&path, false)?;
        let host = std::env::consts::ARCH;
        targets
            .iter()
            .find(|target| target.0.starts_with(host))
            .or_else(|| targets.first())
            .copied()
            .context("Stardew has no supported game architecture")
    }

    pub(crate) fn check_library(self, path: &Path) -> Result<()> {
        ensure!(
            inspect(path, true)?.contains(&self),
            "{} is not a native library for {}",
            path.display(),
            self.0
        );
        Ok(())
    }
}

fn inspect(path: &Path, library: bool) -> Result<Vec<Target>> {
    let mut header = Vec::new();
    File::open(path)
        .with_context(|| format!("opening {}", path.display()))?
        .take(4096)
        .read_to_end(&mut header)?;
    let u16_at = |at| {
        header
            .get(at..at + 2)
            .map(|b| u16::from_le_bytes(b.try_into().unwrap()))
    };
    let u32_at = |at| {
        header
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    };
    let be32_at = |at| {
        header
            .get(at..at + 4)
            .map(|b| u32::from_be_bytes(b.try_into().unwrap()))
    };
    let mach = |cpu| match cpu {
        0x01000007 => Some(Target("x86_64-apple-darwin")),
        0x0100000c => Some(Target("aarch64-apple-darwin")),
        _ => None,
    };
    let targets: Vec<_> = if header.starts_with(b"\xcf\xfa\xed\xfe") {
        let file_type = if library { 6 } else { 2 };
        ensure!(
            u32_at(12) == Some(file_type),
            "unexpected Mach-O image type in {}",
            path.display()
        );
        u32_at(4).and_then(mach).into_iter().collect()
    } else if !library && matches!(be32_at(0), Some(0xcafebabe | 0xcafebabf)) {
        let stride = if be32_at(0) == Some(0xcafebabf) {
            32
        } else {
            20
        };
        let count = be32_at(4).unwrap_or_default().min(64) as usize;
        (0..count)
            .filter_map(|index| be32_at(8 + index * stride).and_then(mach))
            .collect()
    } else if header.starts_with(b"\x7fELF\x02\x01") {
        ensure!(
            !library || u16_at(16) == Some(3),
            "expected an ELF shared library"
        );
        match u16_at(18) {
            Some(62) => vec![Target("x86_64-unknown-linux-gnu")],
            Some(183) => vec![Target("aarch64-unknown-linux-gnu")],
            _ => Vec::new(),
        }
    } else if header.starts_with(b"MZ") {
        let offset = u32_at(0x3c).context("invalid PE header")? as usize;
        ensure!(
            offset <= 4000 && header.get(offset..offset + 4) == Some(b"PE\0\0"),
            "invalid PE image"
        );
        ensure!(
            u16_at(offset + 22).is_some_and(|flags| (flags & 0x2000 != 0) == library),
            "unexpected PE image type"
        );
        match u16_at(offset + 4) {
            Some(0x8664) => vec![Target("x86_64-pc-windows-msvc")],
            Some(0xaa64) => vec![Target("aarch64-pc-windows-msvc")],
            _ => Vec::new(),
        }
    } else {
        bail!("{} is not a supported native binary", path.display());
    };
    ensure!(
        !targets.is_empty(),
        "unsupported CPU architecture in {}",
        path.display()
    );
    Ok(targets)
}
