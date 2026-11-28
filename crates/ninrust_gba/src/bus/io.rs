//! IO register dispatch (0x04000000..0x040003FF and the memory-control word).

use super::Bus;
use crate::irq::IRQ_SERIAL;

const SIOCNT: u32 = 0x128;

impl Bus {
    fn is_memctrl(addr: u32) -> bool {
        addr & 0xFFFC == 0x0800
    }

    fn io_serial_index(off: u32) -> Option<usize> {
        match off {
            0x120..=0x12F | 0x134..=0x15F => Some(((off - 0x120) >> 1) as usize),
            _ => None,
        }
    }

    pub(super) fn io_read16(&mut self, addr: u32) -> u16 {
        let off = addr & 0x00FF_FFFE;
        if off >= 0x400 {
            return if Self::is_memctrl(addr) {
                (self.memctrl >> ((addr & 2) * 8)) as u16
            } else {
                0
            };
        }
        match off {
            0x00..=0x5F => self.ppu.read_io16(off),
            0x60..=0xAF => self.apu.read_io16(off),
            0xB0..=0xDF => self.dma.read_io16(off),
            0x100..=0x10F => self.timers.read_io16(off),
            0x130..=0x133 => self.keypad.read_io16(off),
            0x200 | 0x202 | 0x208 => self.irq.read_io16(off),
            0x204 => self.waitcnt,
            0x300 => u16::from(self.postflg),
            _ => Self::io_serial_index(off).map_or(0, |i| self.serial[i]),
        }
    }

    pub(super) fn io_read32(&mut self, addr: u32) -> u32 {
        if addr & 0x00FF_FFFF >= 0x400 {
            return if Self::is_memctrl(addr) {
                self.memctrl
            } else {
                0
            };
        }
        let lo = u32::from(self.io_read16(addr));
        lo | u32::from(self.io_read16(addr + 2)) << 16
    }

    pub(super) fn io_read8(&mut self, addr: u32) -> u8 {
        let off = addr & 0x00FF_FFFF;
        if off >= 0x400 {
            return (self.io_read16(addr & !1) >> ((addr & 1) * 8)) as u8;
        }
        match off {
            0x00..=0x5F => self.ppu.read_io8(off),
            0x60..=0xAF => self.apu.read_io8(off),
            0xB0..=0xDF => self.dma.read_io8(off),
            0x100..=0x10F => self.timers.read_io8(off),
            0x130..=0x133 => self.keypad.read_io8(off),
            0x200..=0x203 | 0x208 | 0x209 => self.irq.read_io8(off),
            0x300 => self.postflg,
            _ => (self.io_read16(addr & !1) >> ((addr & 1) * 8)) as u8,
        }
    }

    pub(super) fn io_write16(&mut self, addr: u32, v: u16) {
        let off = addr & 0x00FF_FFFE;
        if off >= 0x400 {
            if Self::is_memctrl(addr) {
                let sh = (addr & 2) * 8;
                self.memctrl = (self.memctrl & !(0xFFFF << sh)) | u32::from(v) << sh;
            }
            return;
        }
        match off {
            0x00..=0x5F => self.ppu.write_io16(off, v),
            0x60..=0xAF => self.apu.write_io16(off, v),
            0xB0..=0xDF => self.dma.write_io16(off, v),
            0x100..=0x10F => self.timers.write_io16(off, v),
            0x130..=0x133 => self.keypad.write_io16(off, v),
            0x200 | 0x202 | 0x208 => self.irq.write_io16(off, v),
            0x204 => self.waitcnt = v & 0x7FFF,
            0x300 => {
                self.postflg = (v & 1) as u8;
                self.haltcnt_write((v >> 8) as u8);
            }
            _ => {
                if let Some(i) = Self::io_serial_index(off) {
                    self.serial[i] = v;
                    if off == SIOCNT && v & 0x80 != 0 {
                        self.serial[i] &= !0x80;
                        if v & 0x4000 != 0 {
                            self.irq.request(IRQ_SERIAL);
                        }
                    }
                }
            }
        }
    }

    pub(super) fn io_write32(&mut self, addr: u32, v: u32) {
        if addr & 0x00FF_FFFF >= 0x400 {
            if Self::is_memctrl(addr) {
                self.memctrl = v;
            }
            return;
        }
        self.io_write16(addr, v as u16);
        self.io_write16(addr + 2, (v >> 16) as u16);
    }

    pub(super) fn io_write8(&mut self, addr: u32, v: u8) {
        let off = addr & 0x00FF_FFFF;
        if off < 0x400 {
            match off {
                0x00..=0x5F => return self.ppu.write_io8(off, v),
                0x60..=0xAF => return self.apu.write_io8(off, v),
                0xB0..=0xDF => return self.dma.write_io8(off, v),
                0x100..=0x10F => return self.timers.write_io8(off, v),
                0x130..=0x133 => return self.keypad.write_io8(off, v),
                0x200..=0x203 | 0x208 | 0x209 => return self.irq.write_io8(off, v),
                0x300 => return self.postflg = v & 1,
                0x301 => return self.haltcnt_write(v),
                _ => {}
            }
        }
        let base = addr & !1;
        let sh = (addr & 1) * 8;
        let cur = self.io_read16(base);
        self.io_write16(base, (cur & !(0xFF << sh)) | u16::from(v) << sh);
    }

    /// HALTCNT: bit 7 clear = halt, set = stop (both wait for an interrupt here).
    fn haltcnt_write(&mut self, _v: u8) {
        self.halted = true;
    }
}
