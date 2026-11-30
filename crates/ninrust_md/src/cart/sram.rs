//! Cartridge SRAM mapped from the header's external RAM declaration.

use super::header::RamInfo;

/// Which bus bytes carry the SRAM data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SramKind {
    /// Odd bytes only (D0-D7).
    Odd,
    /// Even bytes only (D8-D15).
    Even,
    /// Both bytes (16-bit words).
    Word,
}

/// Cartridge SRAM.
#[derive(Debug, Clone)]
pub struct Sram {
    pub(super) kind: SramKind,
    /// First address of the area (rounded down to even).
    pub(super) base: u32,
    /// Last address of the area (inclusive).
    pub(super) end: u32,
    /// Battery backed (persisted by the frontend).
    pub battery: bool,
    /// The area overlaps the ROM, so it is only visible when `$A130F1` bit 0 is set.
    pub(super) switched: bool,
    pub(super) data: Vec<u8>,
    pub(super) dirty: bool,
}

impl Sram {
    /// Builds the SRAM from the header, or `None` when the declaration is unusable.
    pub fn from_header(info: &RamInfo, rom_len: usize) -> Option<Self> {
        let kind = match info.kind & 0x18 {
            0x18 => SramKind::Odd,
            0x10 => SramKind::Even,
            0x00 => SramKind::Word,
            _ => return None,
        };
        if info.start < 0x20_0000 || info.end < info.start || info.end > 0x3F_FFFF {
            return None;
        }
        let base = info.start & !1;
        let span = (info.end - base + 1) as usize;
        let size = match kind {
            SramKind::Word => span & !1,
            _ => span.div_ceil(2),
        };
        if size == 0 || size > 0x10_0000 {
            return None;
        }
        Some(Self {
            kind,
            base,
            end: info.end,
            battery: info.kind & 0x40 != 0,
            switched: (info.start as usize) < rom_len,
            data: vec![0; size],
            dirty: false,
        })
    }

    /// Data index for a byte address, if the SRAM drives that byte.
    fn index(&self, addr: u32) -> Option<usize> {
        if addr < self.base || addr > self.end {
            return None;
        }
        let off = (addr - self.base) as usize;
        let idx = match self.kind {
            SramKind::Odd if off & 1 == 1 => off >> 1,
            SramKind::Even if off & 1 == 0 => off >> 1,
            SramKind::Word => off,
            _ => return None,
        };
        (idx < self.data.len()).then_some(idx)
    }

    /// True when `addr` lies in the declared area.
    pub fn covers(&self, addr: u32) -> bool {
        addr >= self.base && addr <= self.end
    }

    pub(super) fn read8(&self, addr: u32) -> u8 {
        self.index(addr).map_or(0, |i| self.data[i])
    }

    pub(super) fn write8(&mut self, addr: u32, value: u8) {
        if let Some(i) = self.index(addr)
            && self.data[i] != value
        {
            self.data[i] = value;
            self.dirty = true;
        }
    }

    /// Raw contents.
    pub fn data(&self) -> &[u8] {
        &self.data
    }
}
