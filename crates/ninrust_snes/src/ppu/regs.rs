//! PPU registers `$2100-$2133` and their write behaviour.

/// Sign-extends a 13-bit value.
fn sext13(v: u16) -> i16 {
    ((v << 3) as i16) >> 3
}

/// PPU registers `$2100-$2133` (one public field per register).
#[derive(Clone, Default)]
pub struct PpuRegs {
    /// `$2100` INIDISP: forced blank (bit 7) and brightness (bits 0-3).
    pub inidisp: u8,
    /// `$2101` OBJSEL: size (bits 7-5), name gap (4-3), name base (2-0).
    pub obsel: u8,
    /// `$2105` BGMODE.
    pub bgmode: u8,
    /// `$2106` MOSAIC: size (bits 7-4), per-BG enable (bits 3-0).
    pub mosaic: u8,
    /// `$2107-$210A` BG1SC-BG4SC.
    pub bgsc: [u8; 4],
    /// `$210B-$210C` BG12NBA and BG34NBA.
    pub bgnba: [u8; 2],
    /// BG1-BG4 horizontal scroll registers as the hardware keeps them: the
    /// 10-bit scroll is in bits 0-9, and bits 10-15 still hold the high bits of
    /// the last byte written, because the next write reuses that byte's low
    /// 3 bits. Read the scroll through [`PpuRegs::hofs`].
    pub bg_hofs: [u16; 4],
    /// BG1-BG4 vertical scroll (10 bits).
    pub bg_vofs: [u16; 4],
    /// Mode 7 horizontal scroll (13 bits, signed), written through `$210D`.
    pub m7hofs: i16,
    /// Mode 7 vertical scroll (13 bits, signed), written through `$210E`.
    pub m7vofs: i16,
    /// `$2115` VMAIN.
    pub vmain: u8,
    /// `$211A` M7SEL.
    pub m7sel: u8,
    /// `$211B` M7A (8.8 signed).
    pub m7a: i16,
    /// `$211C` M7B (8.8 signed).
    pub m7b: i16,
    /// `$211D` M7C (8.8 signed).
    pub m7c: i16,
    /// `$211E` M7D (8.8 signed).
    pub m7d: i16,
    /// `$211F` M7X centre (13 bits, signed).
    pub m7x: i16,
    /// `$2120` M7Y centre (13 bits, signed).
    pub m7y: i16,
    /// `$2123-$2125` W12SEL, W34SEL, WOBJSEL.
    pub wsel: [u8; 3],
    /// `$2126-$2129` WH0-WH3 (window edges).
    pub wh: [u8; 4],
    /// `$212A` WBGLOG.
    pub wbglog: u8,
    /// `$212B` WOBJLOG.
    pub wobjlog: u8,
    /// `$212C` TM.
    pub tm: u8,
    /// `$212D` TS.
    pub ts: u8,
    /// `$212E` TMW.
    pub tmw: u8,
    /// `$212F` TSW.
    pub tsw: u8,
    /// `$2130` CGWSEL.
    pub cgwsel: u8,
    /// `$2131` CGADSUB.
    pub cgadsub: u8,
    /// `$2132` COLDATA fixed colour channels (R, G, B; 5 bits each).
    pub fixed: [u8; 3],
    /// `$2133` SETINI.
    pub setini: u8,
    /// Shared previous-byte latch of the BG scroll registers.
    pub bg_latch: u8,
    /// Shared previous-byte latch of the mode 7 registers.
    pub m7_latch: u8,
}

impl PpuRegs {
    /// Handles a write to a register that does not touch the memories
    /// (`$2100`, `$2101`, `$2105-$2114`, `$211A-$2120`, `$2123-$2133`).
    pub fn write(&mut self, reg: u8, value: u8) {
        let v16 = u16::from(value);
        match reg {
            0x00 => self.inidisp = value,
            0x01 => self.obsel = value,
            0x05 => self.bgmode = value,
            0x06 => self.mosaic = value,
            0x07..=0x0A => self.bgsc[usize::from(reg - 0x07)] = value,
            0x0B | 0x0C => self.bgnba[usize::from(reg - 0x0B)] = value,
            0x0D..=0x14 => self.write_scroll(reg - 0x0D, value),
            0x15 => self.vmain = value,
            0x1A => self.m7sel = value,
            0x1B..=0x20 => {
                let word = (v16 << 8) | u16::from(self.m7_latch);
                match reg {
                    0x1B => self.m7a = word as i16,
                    0x1C => self.m7b = word as i16,
                    0x1D => self.m7c = word as i16,
                    0x1E => self.m7d = word as i16,
                    0x1F => self.m7x = sext13(word),
                    _ => self.m7y = sext13(word),
                }
                self.m7_latch = value;
            }
            0x23..=0x25 => self.wsel[usize::from(reg - 0x23)] = value,
            0x26..=0x29 => self.wh[usize::from(reg - 0x26)] = value,
            0x2A => self.wbglog = value,
            0x2B => self.wobjlog = value,
            0x2C => self.tm = value,
            0x2D => self.ts = value,
            0x2E => self.tmw = value,
            0x2F => self.tsw = value,
            0x30 => self.cgwsel = value,
            0x31 => self.cgadsub = value,
            0x32 => {
                let level = value & 0x1F;
                for (i, slot) in self.fixed.iter_mut().enumerate() {
                    if value & (0x20 << i) != 0 {
                        *slot = level;
                    }
                }
            }
            0x33 => self.setini = value,
            _ => {}
        }
    }

    /// Double-write scroll registers; `index` is `reg - 0x0D` (0..=7).
    fn write_scroll(&mut self, index: u8, value: u8) {
        let bg = usize::from(index >> 1);
        let v16 = u16::from(value);
        if index & 1 == 0 {
            let prev = (self.bg_hofs[bg] >> 8) & 7;
            let low = u16::from(self.bg_latch & 0xF8);
            self.bg_hofs[bg] = (v16 << 8) | low | prev;
        } else {
            self.bg_vofs[bg] = ((v16 << 8) | u16::from(self.bg_latch)) & 0x3FF;
        }
        if bg == 0 {
            let word = sext13((v16 << 8) | u16::from(self.m7_latch));
            if index & 1 == 0 {
                self.m7hofs = word;
            } else {
                self.m7vofs = word;
            }
            self.m7_latch = value;
        }
        self.bg_latch = value;
    }

    /// Signed 24-bit product read through `MPYL/M/H` (M7A x high byte of M7B).
    pub fn mpy(&self) -> i32 {
        i32::from(self.m7a) * i32::from((self.m7b >> 8) as i8)
    }
}
