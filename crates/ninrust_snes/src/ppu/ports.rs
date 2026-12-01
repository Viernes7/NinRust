//! CPU-visible PPU register ports `$2100-$213F`.

use super::Ppu;

impl Ppu {
    /// Writes register `$21xx` (`reg` is the low byte).
    pub fn write(&mut self, reg: u8, value: u8) {
        let vmain = self.regs.vmain;
        match reg {
            0x02 => self.mem.write_oamadd(false, value),
            0x03 => self.mem.write_oamadd(true, value),
            0x04 => self.mem.write_oamdata(value),
            0x16 => self.mem.write_vmadd(false, value, vmain),
            0x17 => self.mem.write_vmadd(true, value, vmain),
            0x18 => self.mem.write_vmdata(false, value, vmain),
            0x19 => self.mem.write_vmdata(true, value, vmain),
            0x21 => self.mem.write_cgadd(value),
            0x22 => self.mem.write_cgdata(value),
            _ => self.regs.write(reg, value),
        }
    }

    /// Reads register `$21xx`; write-only registers return `mdr`.
    pub fn read(&mut self, reg: u8, mdr: u8) -> u8 {
        let vmain = self.regs.vmain;
        match reg {
            0x34..=0x36 => ((self.regs.mpy() as u32) >> (8 * u32::from(reg - 0x34))) as u8,
            0x38 => self.mem.read_oamdata(),
            0x39 => self.mem.read_vmdata(false, vmain),
            0x3A => self.mem.read_vmdata(true, vmain),
            0x3B => self.mem.read_cgdata(mdr),
            0x3C => {
                let high = self.hct_high;
                self.hct_high = !high;
                Self::counter_byte(self.ophct, high, mdr)
            }
            0x3D => {
                let high = self.vct_high;
                self.vct_high = !high;
                Self::counter_byte(self.opvct, high, mdr)
            }
            0x3E => {
                let mut v = 0x01 | (mdr & 0x10);
                if self.time_over {
                    v |= 0x80;
                }
                if self.range_over {
                    v |= 0x40;
                }
                v
            }
            0x3F => {
                let mut v = 0x02 | (mdr & 0x20);
                v |= u8::from(self.field) << 7;
                v |= u8::from(self.latched) << 6;
                v |= u8::from(self.pal) << 4;
                self.latched = false;
                self.hct_high = false;
                self.vct_high = false;
                v
            }
            _ => mdr,
        }
    }

    fn counter_byte(value: u16, high: bool, mdr: u8) -> u8 {
        if high {
            ((value >> 8) as u8 & 1) | (mdr & 0xFE)
        } else {
            value as u8
        }
    }
}
