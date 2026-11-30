//! Mega Drive ROM header (0x100-0x1FF) parsing.

use ninrust_core::error::{CoreError, CoreResult};
/// Set of regions a cartridge declares support for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Regions {
    /// Japan (NTSC).
    pub japan: bool,
    /// United States / Americas (NTSC).
    pub usa: bool,
    /// Europe (PAL).
    pub europe: bool,
}

/// External RAM declaration found at 0x1B0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RamInfo {
    /// Type byte (0xF8, 0xF0, 0xE0, 0xB8, ...). Bit 6 means battery backed.
    pub kind: u8,
    /// First address of the RAM.
    pub start: u32,
    /// Last address of the RAM (inclusive).
    pub end: u32,
}

/// Parsed cartridge header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdHeader {
    /// Console name (0x100).
    pub console: String,
    /// Domestic title (0x120).
    pub domestic_title: String,
    /// Overseas title (0x150).
    pub overseas_title: String,
    /// Product code (0x180).
    pub product_code: String,
    /// I/O support characters (0x190).
    pub io_support: String,
    /// Declared ROM start address (0x1A0).
    pub rom_start: u32,
    /// Declared ROM end address (0x1A4).
    pub rom_end: u32,
    /// External RAM declaration, if the "RA" marker is present.
    pub ram: Option<RamInfo>,
    /// Raw region field (0x1F0..0x1F3).
    pub region_field: [u8; 3],
}

fn text(rom: &[u8], start: usize, len: usize) -> String {
    let bytes = rom.get(start..start + len).unwrap_or(&[]);
    let s: String = bytes
        .iter()
        .map(|&b| {
            if (0x20..0x7F).contains(&b) {
                b as char
            } else {
                ' '
            }
        })
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn be32(rom: &[u8], at: usize) -> u32 {
    rom.get(at..at + 4)
        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

impl MdHeader {
    /// Parses the header of a de-interleaved ROM image.
    pub fn parse(rom: &[u8]) -> CoreResult<Self> {
        if rom.len() < 0x200 {
            return Err(CoreError::RomTooSmall {
                expected: 0x200,
                actual: rom.len(),
            });
        }
        // The "SEGA" marker is only checked by TMSS consoles; the model 1 hardware we
        // emulate boots without it, so a missing marker is not an error. Fields are
        // parsed best-effort and may hold garbage (unknown region codes fall back to
        // the default region, see `MdRegion::detect`).
        let ram = if &rom[0x1B0..0x1B2] == b"RA" {
            Some(RamInfo {
                kind: rom[0x1B2],
                start: be32(rom, 0x1B4),
                end: be32(rom, 0x1B8),
            })
        } else {
            None
        };
        Ok(Self {
            console: text(rom, 0x100, 16),
            domestic_title: text(rom, 0x120, 48),
            overseas_title: text(rom, 0x150, 48),
            product_code: text(rom, 0x180, 14),
            io_support: text(rom, 0x190, 16),
            rom_start: be32(rom, 0x1A0),
            rom_end: be32(rom, 0x1A4),
            ram,
            region_field: [rom[0x1F0], rom[0x1F1], rom[0x1F2]],
        })
    }

    /// True when "SEGA" appears in the console name field.
    pub fn has_sega_marker(rom: &[u8]) -> bool {
        rom.get(0x100..0x110)
            .is_some_and(|f| f.windows(4).any(|w| w == b"SEGA"))
    }

    /// True when the I/O field lists the 6-button pad.
    pub fn supports_six_button(&self) -> bool {
        self.io_support.contains('6')
    }

    /// True when the header declares battery-backed external RAM.
    pub fn has_battery(&self) -> bool {
        self.ram.is_some_and(|r| r.kind & 0x40 != 0)
    }

    /// Regions declared by the header (old J/U/E letters or new hex digit).
    pub fn region_codes(&self) -> Regions {
        let mut r = Regions::default();
        let first = self.region_field.iter().copied().find(|&b| b != b' ');
        match first {
            Some(b'J' | b'U' | b'E') => {
                for &b in &self.region_field {
                    match b {
                        b'J' => r.japan = true,
                        b'U' => r.usa = true,
                        b'E' => r.europe = true,
                        _ => {}
                    }
                }
            }
            Some(d) if d.is_ascii_hexdigit() => {
                let v = (d as char).to_digit(16).unwrap_or(0);
                r.japan = v & 1 != 0;
                r.usa = v & 4 != 0;
                r.europe = v & 8 != 0;
            }
            _ => {}
        }
        r
    }
}
