//! System detection from ROM signatures and file extensions.

use ninrust_core::SystemKind;

use super::{header_gb, header_gba, header_md, header_nes, header_snes};

/// A parsed cartridge header of any supported system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CartridgeHeader {
    /// Game Boy / Game Boy Color.
    GameBoy(header_gb::GbHeader),
    /// NES.
    Nes(header_nes::NesHeader),
    /// Game Boy Advance.
    Gba(header_gba::GbaHeader),
    /// Mega Drive / Genesis.
    MegaDrive(header_md::MdHeader),
    /// SNES.
    Snes(header_snes::SnesHeader),
}

impl CartridgeHeader {
    /// One-line description of the header.
    pub fn summary(&self) -> String {
        match self {
            CartridgeHeader::GameBoy(h) => h.summary(),
            CartridgeHeader::Nes(h) => h.summary(),
            CartridgeHeader::Gba(h) => h.summary(),
            CartridgeHeader::MegaDrive(h) => h.summary(),
            CartridgeHeader::Snes(h) => h.summary(),
        }
    }
}

fn extension(file_name: &str) -> Option<String> {
    std::path::Path::new(file_name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
}

fn kind_from_extension(ext: &str) -> Option<SystemKind> {
    SystemKind::ALL
        .into_iter()
        .find(|k| k.extensions().contains(&ext))
}

/// Whether the file name has a ROM extension or `zip`.
pub fn is_supported_extension(file_name: &str) -> bool {
    extension(file_name).is_some_and(|e| e == "zip" || kind_from_extension(&e).is_some())
}

/// Detects the system (and header, when parseable) of a ROM.
///
/// Signatures win over the extension; SNES (no magic) is only probed when the
/// extension is `smc`/`sfc` or does not identify any system.
pub fn detect(data: &[u8], file_name: &str) -> Option<(SystemKind, Option<CartridgeHeader>)> {
    if let Some(h) = header_nes::parse(data) {
        return Some((SystemKind::Nes, Some(CartridgeHeader::Nes(h))));
    }
    if let Some(h) = header_gb::parse(data) {
        return Some((h.kind(), Some(CartridgeHeader::GameBoy(h))));
    }
    if let Some(h) = header_gba::parse(data) {
        return Some((SystemKind::GameBoyAdvance, Some(CartridgeHeader::Gba(h))));
    }
    if let Some(h) = header_md::parse(data) {
        return Some((SystemKind::MegaDrive, Some(CartridgeHeader::MegaDrive(h))));
    }
    let ext_kind = extension(file_name).and_then(|e| kind_from_extension(&e));
    if (ext_kind == Some(SystemKind::Snes) || ext_kind.is_none())
        && let Some(h) = header_snes::parse(data)
    {
        return Some((SystemKind::Snes, Some(CartridgeHeader::Snes(h))));
    }
    ext_kind.map(|k| (k, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_wins_over_extension() {
        let d = header_nes::tests::synthetic(1, 1, 0, 0);
        let (k, h) = detect(&d, "game.gba").unwrap();
        assert_eq!(k, SystemKind::Nes);
        assert!(h.is_some());
        let (k, _) = detect(&header_gb::tests::synthetic(0x80), "x.nes").unwrap();
        assert_eq!(k, SystemKind::GameBoyColor);
        let (k, _) = detect(&header_gba::tests::synthetic(), "x.bin").unwrap();
        assert_eq!(k, SystemKind::GameBoyAdvance);
        let (k, _) = detect(&header_md::tests::synthetic(), "x.gb").unwrap();
        assert_eq!(k, SystemKind::MegaDrive);
    }

    #[test]
    fn snes_and_extension_fallback() {
        let (k, h) = detect(&header_snes::tests::synthetic(), "a.SMC").unwrap();
        assert_eq!(k, SystemKind::Snes);
        assert!(h.is_some());
        let (k, h) = detect(&[1, 2, 3], "a.GEN").unwrap();
        assert_eq!(k, SystemKind::MegaDrive);
        assert!(h.is_none());
        assert_eq!(detect(&[1], "a.bin").unwrap().0, SystemKind::MegaDrive);
    }

    #[test]
    fn unknown_and_extensions() {
        assert!(detect(&[1, 2, 3], "a.txt").is_none());
        assert!(detect(&[1, 2, 3], "noext").is_none());
        assert!(is_supported_extension("a.ZIP"));
        assert!(is_supported_extension("a.sfc"));
        assert!(!is_supported_extension("a.txt"));
        assert!(!is_supported_extension("a.save"));
    }
}
