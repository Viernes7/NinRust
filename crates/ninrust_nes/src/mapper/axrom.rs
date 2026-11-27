//! Mapper 7 (AxROM): 32 KiB PRG banking and single-screen mirroring select.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::board::{Board, MapperConfig};
use super::memory::CartMemory;
use super::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// Mapper 7 (AxROM).
#[derive(Debug, Clone)]
pub struct Axrom {
    bank: u8,
    screen_b: bool,
}

impl Axrom {
    /// Builds the board from the header configuration.
    pub fn new(_config: &MapperConfig) -> Self {
        Self {
            bank: 0,
            screen_b: false,
        }
    }
}

impl Board for Axrom {
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        match addr {
            0x6000..=0x7FFF => mem.prg_ram_read(usize::from(addr - 0x6000)),
            0x8000..=0xFFFF => {
                Some(mem.prg_read(0x8000, usize::from(self.bank), usize::from(addr - 0x8000)))
            }
            _ => None,
        }
    }

    fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        match addr {
            0x6000..=0x7FFF => mem.prg_ram_write(usize::from(addr - 0x6000), value),
            0x8000..=0xFFFF => {
                self.bank = value & 0x07;
                self.screen_b = value & 0x10 != 0;
            }
            _ => {}
        }
    }

    fn chr_read(&mut self, mem: &mut CartMemory, addr: u16, _kind: FetchKind) -> u8 {
        mem.chr_read(0x2000, 0, usize::from(addr))
    }

    fn chr_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        mem.chr_write(0x2000, 0, usize::from(addr), value);
    }

    fn mirroring(&self) -> Mirroring {
        if self.screen_b {
            Mirroring::SingleScreenB
        } else {
            Mirroring::SingleScreenA
        }
    }

    fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.bank);
        w.write_bool(self.screen_b);
    }

    fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.bank = r.read_u8()?;
        self.screen_b = r.read_bool()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(number: u16) -> MapperConfig {
        MapperConfig {
            number,
            submapper: 0,
            mirroring: Mirroring::Vertical,
            prg_rom_len: 0x10000,
            chr_len: 0x8000,
            chr_is_ram: false,
            prg_ram_len: 0,
            battery: false,
        }
    }

    /// 64 KiB PRG (bank n of 16 KiB holds n), 32 KiB CHR (8 KiB bank n holds 0x80+n).
    fn memory() -> CartMemory {
        let prg: Vec<u8> = (0..0x10000usize).map(|i| (i / 0x4000) as u8).collect();
        let chr: Vec<u8> = (0..0x8000usize)
            .map(|i| 0x80 + (i / 0x2000) as u8)
            .collect();
        CartMemory::new(&prg, &chr, 0, 0)
    }

    #[test]
    fn selects_bank_and_single_screen() {
        let mut mem = memory();
        let mut b = Axrom::new(&config(7));
        assert_eq!(b.mirroring(), Mirroring::SingleScreenA);
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(0));
        b.cpu_write(&mut mem, 0x8000, 0x11);
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(2));
        assert_eq!(b.mirroring(), Mirroring::SingleScreenB);
        b.cpu_write(&mut mem, 0xFFFF, 0x00);
        assert_eq!(b.mirroring(), Mirroring::SingleScreenA);
    }
}
