//! CPU-visible registers ($5000-$5FFF) and CPU memory routing.

use super::Mmc5;
use crate::mapper::memory::CartMemory;

impl Mmc5 {
    pub(super) fn read_cpu(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        match addr {
            0x5010 | 0x5015 => Some(0),
            0x5204 => {
                let v = u8::from(self.irq_pending) << 7 | u8::from(self.in_frame) << 6;
                self.irq_pending = false;
                Some(v)
            }
            0x5205 => Some((u16::from(self.mult_a) * u16::from(self.mult_b)) as u8),
            0x5206 => Some(((u16::from(self.mult_a) * u16::from(self.mult_b)) >> 8) as u8),
            0x5C00..=0x5FFF if self.exram_mode >= 2 => {
                self.exram.get(usize::from(addr - 0x5C00)).copied()
            }
            0x6000..=0xFFFF => {
                if addr == 0xFFFA || addr == 0xFFFB {
                    self.leave_frame();
                }
                self.prg_read(mem, addr)
            }
            _ => None,
        }
    }

    pub(super) fn write_cpu(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        match addr {
            0x5100 => self.prg_mode = value & 3,
            0x5101 => self.chr_mode = value & 3,
            0x5102 => self.ram_protect_a = value & 3,
            0x5103 => self.ram_protect_b = value & 3,
            0x5104 => self.exram_mode = value & 3,
            0x5105 => self.nt_map = value,
            0x5106 => self.fill_tile = value,
            0x5107 => self.fill_attr = value & 3,
            0x5113..=0x5117 => {
                if let Some(r) = self.prg_regs.get_mut(usize::from(addr - 0x5113)) {
                    *r = value;
                }
            }
            0x5120..=0x5127 => {
                let v = u16::from(value) | u16::from(self.chr_upper) << 8;
                if let Some(r) = self.chr_a.get_mut(usize::from(addr - 0x5120)) {
                    *r = v;
                }
                self.last_set_b = false;
            }
            0x5128..=0x512B => {
                let v = u16::from(value) | u16::from(self.chr_upper) << 8;
                if let Some(r) = self.chr_b.get_mut(usize::from(addr - 0x5128)) {
                    *r = v;
                }
                self.last_set_b = true;
            }
            0x5130 => self.chr_upper = value & 3,
            0x5200 => self.split_ctrl = value,
            0x5201 => self.split_scroll = value,
            0x5202 => self.split_bank = value,
            0x5203 => self.irq_compare = value,
            0x5204 => self.irq_enabled = value & 0x80 != 0,
            0x5205 => self.mult_a = value,
            0x5206 => self.mult_b = value,
            0x5C00..=0x5FFF => self.write_exram(usize::from(addr - 0x5C00), value),
            0x6000..=0xFFFF => self.prg_write(mem, addr, value),
            // $5000-$5015: expansion audio is unsupported; writes ignored.
            _ => {}
        }
    }

    /// Mode 2 is plain RAM; modes 0/1 store the value only while rendering
    /// is in frame (zero otherwise); mode 3 is read-only.
    fn write_exram(&mut self, i: usize, value: u8) {
        let stored = match self.exram_mode {
            2 => value,
            0 | 1 if self.in_frame => value,
            0 | 1 => 0,
            _ => return,
        };
        if let Some(slot) = self.exram.get_mut(i) {
            *slot = stored;
        }
    }
}
