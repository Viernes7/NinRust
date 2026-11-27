//! Mapper 0 (NROM): fixed 16 or 32 KiB PRG and 8 KiB CHR, no registers.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::board::{Board, MapperConfig};
use super::memory::CartMemory;
use super::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// Mapper 0 (NROM).
#[derive(Debug, Clone)]
pub struct Nrom {
    mirroring: Mirroring,
}

impl Nrom {
    /// Builds the board from the header configuration.
    pub fn new(config: &MapperConfig) -> Self {
        Self {
            mirroring: config.mirroring,
        }
    }
}

impl Board for Nrom {
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        match addr {
            0x6000..=0x7FFF => mem.prg_ram_read(usize::from(addr - 0x6000)),
            // A 16 KiB image wraps, which mirrors it at $C000.
            0x8000..=0xFFFF => Some(mem.prg_read(0x8000, 0, usize::from(addr - 0x8000))),
            _ => None,
        }
    }

    fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        if (0x6000..=0x7FFF).contains(&addr) {
            mem.prg_ram_write(usize::from(addr - 0x6000), value);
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

    fn save_state(&self, _w: &mut StateWriter) {}

    fn load_state(&mut self, _r: &mut StateReader) -> CoreResult<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixteen_kib_mirrors_and_ram_works() {
        let config = MapperConfig {
            number: 0,
            submapper: 0,
            mirroring: Mirroring::Vertical,
            prg_rom_len: 0x4000,
            chr_len: 0x2000,
            chr_is_ram: false,
            prg_ram_len: 0x2000,
            battery: false,
        };
        let mut mem = CartMemory::new(&[5; 0x4000], &[9; 0x2000], 0, 0x2000);
        mem.prg_rom[0x10] = 0xAA;
        let mut b = Nrom::new(&config);
        assert_eq!(b.cpu_read(&mut mem, 0xC010), Some(0xAA));
        b.cpu_write(&mut mem, 0x6001, 3);
        assert_eq!(b.cpu_read(&mut mem, 0x6001), Some(3));
        assert_eq!(b.cpu_read(&mut mem, 0x5FFF), None);
        assert_eq!(b.chr_read(&mut mem, 0x10, FetchKind::Cpu), 9);
    }
}
