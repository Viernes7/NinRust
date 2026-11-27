//! Loads ROM files (plain or ZIP) into [`RomImage`]s.

use std::path::{Path, PathBuf};

use ninrust_core::{MAX_ROM_SIZE, RomImage, SystemKind};

use super::detect::{CartridgeHeader, detect};
use super::zip_reader::extract_rom;
use crate::error::{AppError, AppResult};

/// Size of the optional SNES copier header.
const SNES_COPIER_SIZE: usize = 512;

/// A ROM ready to be handed to an emulation core.
#[derive(Debug, Clone)]
pub struct LoadedRom {
    /// The ROM image (copier header already removed for SNES).
    pub rom: RomImage,
    /// Parsed cartridge header, when a signature matched.
    pub header: Option<CartridgeHeader>,
    /// Path (or file name) the ROM came from.
    pub source: PathBuf,
}

/// Builds a [`LoadedRom`] from raw bytes (plain ROM or ZIP archive).
///
/// SNES images with a 512-byte copier header (`len % 1024 == 512`) have that
/// header stripped so cores always see the bare cartridge data.
pub fn load_rom_from_bytes(file_name: &str, bytes: Vec<u8>) -> AppResult<LoadedRom> {
    let is_zip = Path::new(file_name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    let (inner_name, mut data) = if is_zip {
        extract_rom(&bytes)?
    } else {
        (file_name.to_string(), bytes)
    };
    let (kind, header) = if data.is_empty() {
        // Let RomImage report the empty ROM; any kind works.
        (SystemKind::Nes, None)
    } else {
        detect(&data, &inner_name).ok_or_else(|| AppError::UnknownSystem(inner_name.clone()))?
    };
    if kind == SystemKind::Snes && data.len() % 1024 == SNES_COPIER_SIZE {
        data.drain(..SNES_COPIER_SIZE);
    }
    let name = Path::new(&inner_name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| inner_name.clone());
    let rom = RomImage::new(name, kind, data)?;
    Ok(LoadedRom {
        rom,
        header,
        source: PathBuf::from(file_name),
    })
}

/// Reads and identifies the ROM at `path` (read only).
pub fn load_rom(path: &Path) -> AppResult<LoadedRom> {
    let meta = std::fs::metadata(path).map_err(|e| AppError::io(path, e))?;
    let len = usize::try_from(meta.len()).unwrap_or(usize::MAX);
    if len > MAX_ROM_SIZE {
        return Err(ninrust_core::CoreError::RomTooLarge {
            max: MAX_ROM_SIZE,
            actual: len,
        }
        .into());
    }
    let bytes = std::fs::read(path).map_err(|e| AppError::io(path, e))?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut loaded = load_rom_from_bytes(&file_name, bytes)?;
    loaded.source = path.to_path_buf();
    Ok(loaded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::{header_gb, header_nes, header_snes, zip_reader};
    use ninrust_core::CoreError;

    #[test]
    fn empty_rejected() {
        let r = load_rom_from_bytes("a.nes", Vec::new());
        assert!(matches!(r, Err(AppError::Core(CoreError::EmptyRom))));
    }

    #[test]
    fn unknown_rejected() {
        let r = load_rom_from_bytes("a.txt", vec![1, 2, 3]);
        assert!(matches!(r, Err(AppError::UnknownSystem(_))));
    }

    #[test]
    fn nes_and_gb_loaded() {
        let l = load_rom_from_bytes("Game.NES", header_nes::tests::synthetic(1, 1, 0, 0)).unwrap();
        assert_eq!(l.rom.kind(), SystemKind::Nes);
        assert_eq!(l.rom.name(), "Game");
        let l = load_rom_from_bytes("g.gb", header_gb::tests::synthetic(0)).unwrap();
        assert_eq!(l.rom.kind(), SystemKind::GameBoy);
    }

    #[test]
    fn snes_copier_stripped() {
        let mut d = vec![0u8; 512];
        d.extend(header_snes::tests::synthetic());
        let l = load_rom_from_bytes("a.smc", d).unwrap();
        assert_eq!(l.rom.kind(), SystemKind::Snes);
        assert_eq!(l.rom.len() % 1024, 0);
    }

    #[test]
    fn zip_loaded() {
        let z = zip_reader::tests::build_zip(&[("x.gb", &header_gb::tests::synthetic(0))]);
        let l = load_rom_from_bytes("pack.zip", z).unwrap();
        assert_eq!(l.rom.kind(), SystemKind::GameBoy);
        assert_eq!(l.rom.name(), "x");
    }
}
