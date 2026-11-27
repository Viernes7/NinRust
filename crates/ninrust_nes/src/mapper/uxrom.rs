//! Mapper 2 (UxROM): switchable 16 KiB PRG at $8000, last bank fixed at $C000.

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

use super::board::{Board, MapperConfig};
use super::memory::CartMemory;
use super::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// Mapper 2 (UxROM).
#[derive(Debug, Clone)]
pub struct Uxrom {
    bank: u8,
    mirroring: Mirroring,
}

impl Uxrom {
    /// Builds the board from the header configuration.
    pub fn new(config: &MapperConfig) -> Self {
        Self {
            bank: 0,
            mirroring: config.mirroring,
        }
    }
}

impl Board for Uxrom {
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        match addr {
            0x6000..=0x7FFF => mem.prg_ram_read(usize::from(addr - 0x6000)),
            0x8000..=0xBFFF => {
                Some(mem.prg_read(0x4000, usize::from(self.bank), usize::from(addr - 0x8000)))
            }
            0xC000..=0xFFFF => {
                let last = mem.prg_banks(0x4000) - 1;
                Some(mem.prg_read(0x4000, last, usize::from(addr - 0xC000)))
            }
            _ => None,
        }
    }

    fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        match addr {
            0x6000..=0x7FFF => mem.prg_ram_write(usize::from(addr - 0x6000), value),
            0x8000..=0xFFFF => self.bank = value,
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
        self.mirroring
    }

    fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.bank);
        w.write_u8(self.mirroring.to_u8());
    }

    fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.bank = r.read_u8()?;
        self.mirroring = Mirroring::from_u8(r.read_u8()?)
            .ok_or_else(|| CoreError::StateCorrupted("Invalid mirroring.".to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(number: u16, submapper: u8) -> MapperConfig {
        MapperConfig {
            number,
            submapper,
            mirroring: Mirroring::Vertical,
            prg_rom_len: 0x10000,
            chr_len: 0x2000,
            chr_is_ram: true,
            prg_ram_len: 0,
            battery: false,
        }
    }

    fn prg_mem(banks: usize, bank_size: usize) -> CartMemory {
        let prg: Vec<u8> = (0..banks * bank_size)
            .map(|i| (i / bank_size) as u8)
            .collect();
        CartMemory::new(&prg, &[], 0x2000, 0)
    }

    #[test]
    fn switches_low_bank_and_keeps_last_fixed() {
        let mut mem = prg_mem(4, 0x4000);
        let mut b = Uxrom::new(&config(2, 0));
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(0));
        b.cpu_write(&mut mem, 0x8000, 2);
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(2));
        assert_eq!(b.cpu_read(&mut mem, 0xC000), Some(3));
        b.cpu_write(&mut mem, 0xFFFF, 6);
        assert_eq!(b.cpu_read(&mut mem, 0xBFFF), Some(2));
    }
}
