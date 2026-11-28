//! Save-type detection by scanning the ROM for library ID strings.

/// Kind of backup memory on the cartridge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SaveKind {
    /// No save memory.
    None,
    /// 32 KiB battery SRAM.
    Sram,
    /// 64 KiB flash.
    Flash64,
    /// 128 KiB flash (two banks).
    Flash128,
    /// 512 B or 8 KiB serial EEPROM.
    Eeprom,
}

impl SaveKind {
    pub(super) fn to_u8(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Sram => 1,
            Self::Flash64 => 2,
            Self::Flash128 => 3,
            Self::Eeprom => 4,
        }
    }
}

const SIGNATURES: [(&[u8], SaveKind); 6] = [
    (b"EEPROM_V", SaveKind::Eeprom),
    (b"SRAM_V", SaveKind::Sram),
    (b"SRAM_F_V", SaveKind::Sram),
    (b"FLASH_V", SaveKind::Flash64),
    (b"FLASH512_V", SaveKind::Flash64),
    (b"FLASH1M_V", SaveKind::Flash128),
];

/// Scans 4-byte aligned offsets; the first signature found in ROM order wins.
pub fn detect_save_kind(rom: &[u8]) -> SaveKind {
    for off in (0..rom.len()).step_by(4) {
        let tail = &rom[off..];
        for (sig, kind) in SIGNATURES {
            if tail.starts_with(sig) {
                return kind;
            }
        }
    }
    SaveKind::None
}
