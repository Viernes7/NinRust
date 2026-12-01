//! Address decoding for LoROM, HiROM and ExHiROM boards, with DSP-1 placement.

use super::header::Layout;

/// DSP-1 board variants (where DR and SR live).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspBoard {
    /// LoROM up to 1 MiB: DR `$30-$3F`:`$8000-$BFFF`, SR `$C000-$FFFF`.
    LoSmall,
    /// LoROM above 1 MiB: DR `$60-$6F`:`$0000-$3FFF`, SR `$4000-$7FFF`.
    LoLarge,
    /// HiROM: DR `$00-$1F`:`$6000-$6FFF`, SR `$7000-$7FFF`.
    Hi,
}

/// Where a cartridge address lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// ROM at a raw (not yet mirrored) offset.
    Rom(usize),
    /// SRAM at a raw (not yet mirrored) offset.
    Sram(usize),
    /// DSP-1 data register.
    DspData,
    /// DSP-1 status register.
    DspStatus,
    /// Not decoded by the cartridge.
    None,
}

/// Mirrors `offset` into a memory of `size` bytes that need not be a power of two:
/// the part above the largest power of two repeats to fill the address space.
pub fn mirror(offset: usize, size: usize) -> usize {
    if size == 0 {
        return 0;
    }
    let p = 1usize << (usize::BITS - 1 - size.leading_zeros());
    if size == p {
        return offset & (size - 1);
    }
    let o = offset & (2 * p - 1);
    if o < size {
        o
    } else {
        p + mirror(o - p, size - p)
    }
}

fn dsp(board: DspBoard, bank: u8, off: u16) -> Option<Target> {
    let b = bank & 0x7F;
    match board {
        DspBoard::LoSmall if (0x30..=0x3F).contains(&b) && off >= 0x8000 => Some(if off < 0xC000 {
            Target::DspData
        } else {
            Target::DspStatus
        }),
        DspBoard::LoLarge if (0x60..=0x6F).contains(&b) && off < 0x8000 => Some(if off < 0x4000 {
            Target::DspData
        } else {
            Target::DspStatus
        }),
        DspBoard::Hi if b <= 0x1F && (0x6000..0x8000).contains(&off) => Some(if off < 0x7000 {
            Target::DspData
        } else {
            Target::DspStatus
        }),
        _ => None,
    }
}

/// Decodes a cartridge address (`bank`:`off`).
pub fn decode(
    layout: Layout,
    board: Option<DspBoard>,
    has_sram: bool,
    bank: u8,
    off: u16,
) -> Target {
    if let Some(t) = board.and_then(|b| dsp(b, bank, off)) {
        return t;
    }
    let o = off as usize;
    let b = bank as usize;
    match layout {
        Layout::LoRom => {
            if bank == 0x7E || bank == 0x7F {
                return Target::None;
            }
            if off >= 0x8000 {
                return Target::Rom((b & 0x7F) * 0x8000 + (o & 0x7FFF));
            }
            match bank {
                0x70..=0x7D | 0xF0..=0xFF if has_sram => Target::Sram((b & 0x0F) * 0x8000 + o),
                0x40..=0x6F | 0xC0..=0xEF => Target::Rom((b & 0x7F) * 0x8000 + o),
                _ => Target::None,
            }
        }
        Layout::HiRom | Layout::ExHiRom => {
            let ex = layout == Layout::ExHiRom;
            if matches!(bank, 0x20..=0x3F | 0xA0..=0xBF) && (0x6000..0x8000).contains(&off) {
                return if has_sram {
                    Target::Sram((b & 0x1F) * 0x2000 + o - 0x6000)
                } else {
                    Target::None
                };
            }
            match bank {
                0x7E | 0x7F => Target::None,
                0x40..=0x7D => {
                    Target::Rom(if ex { 0x40_0000 } else { 0 } + (b & 0x3F) * 0x10000 + o)
                }
                0xC0..=0xFF => Target::Rom((b & 0x3F) * 0x10000 + o),
                _ if off < 0x8000 => Target::None,
                0x00..=0x3F => Target::Rom(if ex { 0x40_0000 } else { 0 } + b * 0x10000 + o),
                _ => Target::Rom((b & 0x3F) * 0x10000 + o),
            }
        }
    }
}
