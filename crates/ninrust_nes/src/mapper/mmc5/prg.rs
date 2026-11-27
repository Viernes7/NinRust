//! PRG window mapping ($6000-$FFFF).

use super::Mmc5;
use crate::mapper::memory::CartMemory;

const BANK: usize = 0x2000;

impl Mmc5 {
    /// Resolves `addr` (0x6000-0xFFFF) to (is_rom, 8 KiB bank number).
    fn prg_window(&self, addr: u16) -> (bool, usize) {
        if addr < 0x8000 {
            return (false, usize::from(self.prg_regs[0] & 0x0F));
        }
        let w = usize::from((addr - 0x8000) >> 13);
        let (idx, mask) = match (self.prg_mode & 3, w) {
            (0, _) => (4, 3),
            (1, 0 | 1) => (2, 1),
            (1, _) => (4, 1),
            (2, 0 | 1) => (2, 1),
            (2, 2) => (3, 0),
            (2, _) => (4, 0),
            (_, w) => (w + 1, 0),
        };
        let v = self.prg_regs.get(idx).copied().unwrap_or(0xFF);
        let rom = idx == 4 || v & 0x80 != 0;
        (rom, (usize::from(v & 0x7F) & !mask) | (w & mask))
    }

    pub(super) fn prg_read(&self, mem: &CartMemory, addr: u16) -> Option<u8> {
        let (rom, bank) = self.prg_window(addr);
        let off = usize::from(addr) & (BANK - 1);
        if rom {
            Some(mem.prg_read(BANK, bank, off))
        } else {
            mem.prg_ram_read(bank * BANK + off)
        }
    }

    pub(super) fn prg_write(&self, mem: &mut CartMemory, addr: u16, value: u8) {
        if self.ram_protect_a != 2 || self.ram_protect_b != 1 {
            return;
        }
        let (rom, bank) = self.prg_window(addr);
        if !rom {
            mem.prg_ram_write(bank * BANK + (usize::from(addr) & (BANK - 1)), value);
        }
    }
}
