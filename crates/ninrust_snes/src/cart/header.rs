//! SNES header detection: copier header removal, layout scoring and field parsing.

use ninrust_core::{CoreError, CoreResult};

/// ROM mapping layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// LoROM (header at `$7FC0`).
    LoRom,
    /// HiROM (header at `$FFC0`).
    HiRom,
    /// ExHiROM (header at `$40FFC0`).
    ExHiRom,
}

/// Coprocessor present on the cartridge (only the supported ones).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    /// Plain ROM (with or without SRAM).
    None,
    /// NEC DSP-1 (also used for the compatible DSP-2/3/4 chip bytes).
    Dsp1,
}

/// Parsed cartridge header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnesHeader {
    /// Game title (up to 21 characters, non-ASCII bytes shown as `?`).
    pub title: String,
    /// Detected mapping layout.
    pub layout: Layout,
    /// FastROM flag (map mode bit 4).
    pub fast_rom: bool,
    /// Supported coprocessor.
    pub chip: Chip,
    /// Raw chip byte (`$FFD6`).
    pub chip_id: u8,
    /// ROM size in bytes (actual data, copier header excluded).
    pub rom_size: usize,
    /// SRAM size in bytes (0 = none).
    pub sram_size: usize,
    /// Raw region byte (`$FFD9`).
    pub region: u8,
    /// True for PAL (region `$02-$0C` or `$11`).
    pub pal: bool,
}

const CANDIDATES: [(Layout, usize); 3] = [
    (Layout::LoRom, 0x7FC0),
    (Layout::HiRom, 0xFFC0),
    (Layout::ExHiRom, 0x40FFC0),
];

/// Minimum score for a candidate to count as a header.
const MIN_SCORE: u32 = 3;

fn rd16(h: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([h[o], h[o + 1]])
}

fn score(h: &[u8], layout: Layout) -> u32 {
    let mut s = 0;
    if rd16(h, 0x1C).wrapping_add(rd16(h, 0x1E)) == 0xFFFF {
        s += 2;
    }
    let low = h[0x15] & 0x0F;
    let mode_ok = match layout {
        Layout::LoRom => low == 0 || low == 2,
        Layout::HiRom => low == 1 || low == 3,
        Layout::ExHiRom => low == 5,
    };
    if mode_ok {
        s += 1;
    }
    if rd16(h, 0x3C) >= 0x8000 {
        s += 1;
    }
    if h[..0x15].iter().all(|b| (0x20..=0x7E).contains(b)) {
        s += 1;
    }
    s
}

fn chip_name(id: u8) -> String {
    let name = match id {
        0x13..=0x15 | 0x1A => "SuperFX",
        0x25 => "OBC1",
        0x32..=0x35 => "SA-1",
        0x43 | 0x45 => "S-DD1",
        0x55 => "S-RTC",
        0xE3 => "Super Game Boy",
        0xF3 => "CX4",
        0xF5 | 0xF9 => "SPC7110",
        0xF6 => "ST010/ST011/ST018",
        other => return format!("Unknown (chip byte 0x{other:02X})"),
    };
    name.to_string()
}

/// Returns the ROM body (copier header removed) and whether one was present.
pub fn strip_copier(data: &[u8]) -> (&[u8], bool) {
    if data.len() % 1024 == 512 {
        (&data[512..], true)
    } else {
        (data, false)
    }
}

/// Detects the layout and parses the header of `body` (copier header already removed).
pub fn parse(body: &[u8]) -> CoreResult<SnesHeader> {
    let mut best: Option<(u32, Layout, &[u8])> = None;
    for (layout, off) in CANDIDATES {
        let Some(h) = body.get(off..off + 0x40) else {
            continue;
        };
        let sc = score(h, layout);
        if best.is_none_or(|(b, _, _)| sc > b) {
            best = Some((sc, layout, h));
        }
    }
    let Some((sc, layout, h)) = best else {
        return Err(CoreError::InvalidHeader(
            "ROM is too small to contain a SNES header".to_string(),
        ));
    };
    if sc < MIN_SCORE {
        return Err(CoreError::InvalidHeader(
            "no recognizable SNES header found".to_string(),
        ));
    }
    let chip_id = h[0x16];
    let chip = match chip_id {
        0x00..=0x02 => Chip::None,
        0x03..=0x05 if layout != Layout::ExHiRom => Chip::Dsp1,
        0x03..=0x05 => {
            return Err(CoreError::UnsupportedCartridge(
                "DSP coprocessor on ExHiROM is not supported yet".to_string(),
            ));
        }
        other => {
            return Err(CoreError::UnsupportedCartridge(format!(
                "{} coprocessor is not supported yet",
                chip_name(other)
            )));
        }
    };
    let sram_code = h[0x18];
    let sram_size = if sram_code == 0 || sram_code > 13 {
        0
    } else {
        1024usize << sram_code
    };
    let region = h[0x19];
    let title: String = h[..0x15]
        .iter()
        .map(|&b| {
            if (0x20..=0x7E).contains(&b) {
                b as char
            } else {
                '?'
            }
        })
        .collect::<String>()
        .trim_end_matches(['?', ' '])
        .to_string();
    Ok(SnesHeader {
        title,
        layout,
        fast_rom: h[0x15] & 0x10 != 0,
        chip,
        chip_id,
        rom_size: body.len(),
        sram_size,
        region,
        pal: matches!(region, 0x02..=0x0C | 0x11),
    })
}
