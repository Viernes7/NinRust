//! iNES 1.0 and NES 2.0 header parsing.

use ninrust_core::error::{CoreError, CoreResult};

use crate::mapper::{Mirroring, default_prg_ram_len};

/// Size of the iNES header in bytes.
pub const HEADER_LEN: usize = 16;
/// Size of the optional trainer in bytes.
pub const TRAINER_LEN: usize = 512;

/// Parsed cartridge header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CartridgeHeader {
    /// PRG ROM size in bytes.
    pub prg_rom_len: usize,
    /// CHR ROM size in bytes (0 when the board uses CHR RAM).
    pub chr_rom_len: usize,
    /// CHR RAM size in bytes.
    pub chr_ram_len: usize,
    /// PRG RAM size in bytes (volatile plus battery-backed).
    pub prg_ram_len: usize,
    /// Mapper number.
    pub mapper: u16,
    /// NES 2.0 submapper (0 for iNES 1.0).
    pub submapper: u8,
    /// Mirroring wired on the board.
    pub mirroring: Mirroring,
    /// Whether PRG RAM is battery-backed.
    pub battery: bool,
    /// Whether a 512-byte trainer precedes the PRG data.
    pub trainer: bool,
    /// Whether the header is in NES 2.0 format.
    pub nes2: bool,
    /// NES 2.0 byte 15 (default expansion device); `None` for iNES 1.0.
    pub expansion_device: Option<u8>,
}

/// NES 2.0 default expansion device value for the Four Score.
pub const EXPANSION_FOUR_SCORE: u8 = 0x02;

impl CartridgeHeader {
    /// Offset of the PRG ROM data inside the file.
    pub fn prg_offset(&self) -> usize {
        HEADER_LEN + if self.trainer { TRAINER_LEN } else { 0 }
    }

    /// Whether the header declares a Four Score (NES 2.0 byte 15 = `$02`).
    pub fn declares_four_score(&self) -> bool {
        self.expansion_device == Some(EXPANSION_FOUR_SCORE)
    }
}

/// Parses the 16-byte header and validates the file length.
pub fn parse(rom: &[u8]) -> CoreResult<CartridgeHeader> {
    let h = rom.get(..HEADER_LEN).ok_or(CoreError::RomTooSmall {
        expected: HEADER_LEN,
        actual: rom.len(),
    })?;
    if h.get(..4) != Some(b"NES\x1A".as_slice()) {
        return Err(CoreError::InvalidHeader(
            "Missing iNES signature.".to_string(),
        ));
    }
    let b = |i: usize| h.get(i).copied().unwrap_or(0);
    let (flags6, flags7) = (b(6), b(7));
    let nes2 = flags7 & 0x0C == 0x08;
    let mirroring = if flags6 & 0x08 != 0 {
        Mirroring::FourScreen
    } else if flags6 & 1 != 0 {
        Mirroring::Vertical
    } else {
        Mirroring::Horizontal
    };
    let junk = h.get(12..16).is_some_and(|t| t.iter().any(|&x| x != 0));
    let mut mapper = u16::from(flags6 >> 4);
    if nes2 || !junk {
        mapper |= u16::from(flags7 & 0xF0);
    }

    let mut hdr = CartridgeHeader {
        prg_rom_len: 0,
        chr_rom_len: 0,
        chr_ram_len: 0,
        prg_ram_len: 0,
        mapper,
        submapper: 0,
        mirroring,
        battery: flags6 & 2 != 0,
        trainer: flags6 & 4 != 0,
        nes2,
        expansion_device: nes2.then(|| b(15) & 0x3F),
    };
    if nes2 {
        fill_nes2(&mut hdr, b(4), b(5), b(8), b(9), b(10), b(11))?;
    } else {
        hdr.prg_rom_len = usize::from(b(4)) * 0x4000;
        hdr.chr_rom_len = usize::from(b(5)) * 0x2000;
        hdr.prg_ram_len = default_prg_ram_len(hdr.mapper);
        hdr.chr_ram_len = if hdr.chr_rom_len == 0 { 0x2000 } else { 0 };
    }
    if hdr.prg_rom_len == 0 {
        return Err(CoreError::InvalidHeader(
            "The ROM has no PRG data.".to_string(),
        ));
    }
    let expected = hdr
        .prg_offset()
        .checked_add(hdr.prg_rom_len)
        .and_then(|n| n.checked_add(hdr.chr_rom_len))
        .ok_or_else(|| CoreError::InvalidHeader("The ROM sizes are too large.".to_string()))?;
    if rom.len() < expected {
        return Err(CoreError::RomTooSmall {
            expected,
            actual: rom.len(),
        });
    }
    Ok(hdr)
}

fn fill_nes2(
    hdr: &mut CartridgeHeader,
    prg_lsb: u8,
    chr_lsb: u8,
    b8: u8,
    b9: u8,
    b10: u8,
    b11: u8,
) -> CoreResult<()> {
    hdr.mapper |= u16::from(b8 & 0x0F) << 8;
    hdr.submapper = b8 >> 4;
    hdr.prg_rom_len = rom_size(prg_lsb, b9 & 0x0F, 0x4000)?;
    hdr.chr_rom_len = rom_size(chr_lsb, b9 >> 4, 0x2000)?;
    hdr.prg_ram_len = ram_size(b10 & 0x0F) + ram_size(b10 >> 4);
    if hdr.prg_ram_len == 0 && matches!(hdr.mapper, 1 | 4 | 5 | 69) {
        hdr.prg_ram_len = default_prg_ram_len(hdr.mapper);
    }
    hdr.chr_ram_len = ram_size(b11 & 0x0F) + ram_size(b11 >> 4);
    if hdr.chr_rom_len == 0 && hdr.chr_ram_len == 0 {
        hdr.chr_ram_len = 0x2000;
    }
    Ok(())
}

fn ram_size(shift: u8) -> usize {
    if shift == 0 { 0 } else { 64usize << shift }
}

fn rom_size(lsb: u8, msb: u8, unit: usize) -> CoreResult<usize> {
    let too_large = || CoreError::InvalidHeader("The ROM sizes are too large.".to_string());
    if msb == 0x0F {
        let exponent = u32::from(lsb >> 2);
        let multiplier = usize::from(lsb & 3) * 2 + 1;
        let base = 1usize.checked_shl(exponent).ok_or_else(too_large)?;
        if exponent >= usize::BITS {
            return Err(too_large());
        }
        return base.checked_mul(multiplier).ok_or_else(too_large);
    }
    let units = (usize::from(msb) << 8) | usize::from(lsb);
    Ok(units * unit)
}
