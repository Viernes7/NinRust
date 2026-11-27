//! LCD register file (0xFF40-0xFF4B) and LCDC bit masks.

use ninrust_core::{CoreResult, StateReader, StateWriter};

/// LCDC bit 0: background and window enable.
pub(super) const LCDC_BG_ENABLE: u8 = 0x01;
/// LCDC bit 1: sprites enable.
pub(super) const LCDC_OBJ_ENABLE: u8 = 0x02;
/// LCDC bit 2: 8x16 sprites.
pub(super) const LCDC_OBJ_TALL: u8 = 0x04;
/// LCDC bit 3: background map select (0x9C00 when set).
pub(super) const LCDC_BG_MAP: u8 = 0x08;
/// LCDC bit 4: tile data select (0x8000 unsigned when set).
pub(super) const LCDC_TILE_DATA: u8 = 0x10;
/// LCDC bit 5: window enable.
pub(super) const LCDC_WINDOW_ENABLE: u8 = 0x20;
/// LCDC bit 6: window map select (0x9C00 when set).
pub(super) const LCDC_WINDOW_MAP: u8 = 0x40;
/// LCDC bit 7: LCD enable.
pub(super) const LCDC_LCD_ENABLE: u8 = 0x80;

/// Plain LCD registers; LY and the STAT mode/coincidence bits live in the PPU.
#[derive(Debug, Clone)]
pub(super) struct Registers {
    pub lcdc: u8,
    /// STAT interrupt enable bits (3-6) only.
    pub stat_enable: u8,
    pub scy: u8,
    pub scx: u8,
    pub lyc: u8,
    pub bgp: u8,
    pub obp0: u8,
    pub obp1: u8,
    pub wy: u8,
    pub wx: u8,
}

impl Registers {
    /// Post-boot register values.
    pub fn new() -> Self {
        Self {
            lcdc: 0x91,
            stat_enable: 0,
            scy: 0,
            scx: 0,
            lyc: 0,
            bgp: 0xFC,
            obp0: 0xFF,
            obp1: 0xFF,
            wy: 0,
            wx: 0,
        }
    }

    /// Returns `true` when every bit of `mask` is set in LCDC.
    pub fn has(&self, mask: u8) -> bool {
        self.lcdc & mask == mask
    }

    /// Reads a register that needs no PPU state (everything but STAT and LY).
    pub fn read_plain(&self, addr: u16) -> Option<u8> {
        Some(match addr {
            0xFF40 => self.lcdc,
            0xFF42 => self.scy,
            0xFF43 => self.scx,
            0xFF45 => self.lyc,
            0xFF47 => self.bgp,
            0xFF48 => self.obp0,
            0xFF49 => self.obp1,
            0xFF4A => self.wy,
            0xFF4B => self.wx,
            _ => return None,
        })
    }

    /// Writes a plain register; returns `false` when `addr` is not one.
    pub fn write_plain(&mut self, addr: u16, value: u8) -> bool {
        match addr {
            0xFF40 => self.lcdc = value,
            0xFF42 => self.scy = value,
            0xFF43 => self.scx = value,
            0xFF45 => self.lyc = value,
            0xFF47 => self.bgp = value,
            0xFF48 => self.obp0 = value,
            0xFF49 => self.obp1 = value,
            0xFF4A => self.wy = value,
            0xFF4B => self.wx = value,
            _ => return false,
        }
        true
    }

    /// Serializes the registers.
    pub fn save(&self, w: &mut StateWriter) {
        for v in [
            self.lcdc,
            self.stat_enable,
            self.scy,
            self.scx,
            self.lyc,
            self.bgp,
            self.obp0,
            self.obp1,
            self.wy,
            self.wx,
        ] {
            w.write_u8(v);
        }
    }

    /// Restores the registers.
    pub fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.lcdc = r.read_u8()?;
        self.stat_enable = r.read_u8()? & 0x78;
        self.scy = r.read_u8()?;
        self.scx = r.read_u8()?;
        self.lyc = r.read_u8()?;
        self.bgp = r.read_u8()?;
        self.obp0 = r.read_u8()?;
        self.obp1 = r.read_u8()?;
        self.wy = r.read_u8()?;
        self.wx = r.read_u8()?;
        Ok(())
    }
}
