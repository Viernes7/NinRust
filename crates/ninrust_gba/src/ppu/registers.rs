//! Display register decode (offsets from 0x04000000).

use super::Ppu;
use super::timing::HBLANK_START;

/// Number of halfword slots (0x00..0x58).
pub(super) const REG_COUNT: usize = 0x2C;

impl Ppu {
    /// DISPCNT.
    pub fn dispcnt(&self) -> u16 {
        self.regs[0]
    }
    /// DISPSTAT as stored (writable bits only).
    pub fn dispstat_raw(&self) -> u16 {
        self.regs[2]
    }
    /// BGxCNT (x in 0..4).
    pub fn bgcnt(&self, bg: usize) -> u16 {
        self.regs[4 + (bg & 3)]
    }
    /// BGxHOFS (9 bits).
    pub fn bg_hofs(&self, bg: usize) -> u16 {
        self.regs[8 + (bg & 3) * 2] & 0x1FF
    }
    /// BGxVOFS (9 bits).
    pub fn bg_vofs(&self, bg: usize) -> u16 {
        self.regs[9 + (bg & 3) * 2] & 0x1FF
    }
    /// Affine parameter for BG2 (`bg` 0) or BG3 (`bg` 1): `n` 0..4 is PA PB PC PD (signed 8.8).
    pub fn affine_param(&self, bg: usize, n: usize) -> i16 {
        self.regs[16 + (bg & 1) * 8 + (n & 3)] as i16
    }
    /// WIN0H, WIN1H, WIN0V, WIN1V (`n` 0..4).
    pub fn win_range(&self, n: usize) -> u16 {
        self.regs[32 + (n & 3)]
    }
    /// WININ.
    pub fn winin(&self) -> u16 {
        self.regs[36]
    }
    /// WINOUT.
    pub fn winout(&self) -> u16 {
        self.regs[37]
    }
    /// MOSAIC.
    pub fn mosaic(&self) -> u16 {
        self.regs[38]
    }
    /// BLDCNT.
    pub fn bldcnt(&self) -> u16 {
        self.regs[40]
    }
    /// BLDALPHA.
    pub fn bldalpha(&self) -> u16 {
        self.regs[41]
    }
    /// BLDY.
    pub fn bldy(&self) -> u16 {
        self.regs[42]
    }

    fn dispstat_read(&self) -> u16 {
        let mut v = self.regs[2] & 0xFF38;
        if (160..=226).contains(&self.line) {
            v |= 1;
        }
        if self.cycle >= HBLANK_START {
            v |= 2;
        }
        if self.line == u32::from(self.regs[2] >> 8) {
            v |= 4;
        }
        v
    }

    /// Reads a 16-bit register; `offset` is relative to 0x04000000.
    pub fn read_io16(&self, offset: u32) -> u16 {
        let o = (offset & !1) as usize;
        if o >= REG_COUNT * 2 {
            return 0;
        }
        match o {
            0x04 => self.dispstat_read(),
            0x06 => self.line as u16,
            // Write-only: scroll, affine, window ranges, mosaic, BLDY.
            0x10..=0x4B if !matches!(o, 0x48 | 0x4A) => 0,
            0x4C..=0x4F | 0x54..=0x57 => 0,
            _ => self.regs[o / 2],
        }
    }

    /// Reads an 8-bit register.
    pub fn read_io8(&self, offset: u32) -> u8 {
        let v = self.read_io16(offset);
        if offset & 1 == 0 {
            v as u8
        } else {
            (v >> 8) as u8
        }
    }

    /// Writes a 16-bit register.
    pub fn write_io16(&mut self, offset: u32, v: u16) {
        let o = (offset & !1) as usize;
        if o >= REG_COUNT * 2 {
            return;
        }
        let i = o / 2;
        match o {
            0x04 => self.regs[i] = v & 0xFF38,
            0x06 => {}
            0x08 | 0x0A => self.regs[i] = v & 0xDFFF,
            0x4E | 0x56 => {}
            0x28 | 0x2A | 0x2C | 0x2E | 0x38 | 0x3A | 0x3C | 0x3E => {
                self.regs[i] = if o & 2 != 0 { v & 0x0FFF } else { v };
                self.reload_one(o >= 0x38, o & 4 != 0);
            }
            _ => self.regs[i] = v,
        }
    }

    /// Writes an 8-bit register, merging into the halfword.
    pub fn write_io8(&mut self, offset: u32, v: u8) {
        let o = offset & !1;
        let cur = if (o as usize) < REG_COUNT * 2 {
            self.regs[o as usize / 2]
        } else {
            0
        };
        let merged = if offset & 1 == 0 {
            (cur & 0xFF00) | u16::from(v)
        } else {
            (cur & 0x00FF) | (u16::from(v) << 8)
        };
        self.write_io16(o, merged);
    }

    fn ref_value(&self, idx: usize) -> i32 {
        let raw = (u32::from(self.regs[idx + 1] & 0x0FFF) << 16) | u32::from(self.regs[idx]);
        ((raw << 4) as i32) >> 4
    }

    /// Reloads one internal reference coordinate from its registers.
    fn reload_one(&mut self, bg3: bool, y: bool) {
        let b = usize::from(bg3);
        if y {
            self.ref_y[b] = self.ref_value(22 + b * 8);
        } else {
            self.ref_x[b] = self.ref_value(20 + b * 8);
        }
    }

    /// Latches both layers' reference points (start of VBlank).
    pub(super) fn latch_references(&mut self) {
        for bg3 in [false, true] {
            self.reload_one(bg3, false);
            self.reload_one(bg3, true);
        }
    }
}
