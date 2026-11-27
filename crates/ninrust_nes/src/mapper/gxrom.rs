//! Mapper 66 (GxROM): 32 KiB PRG bank and 8 KiB CHR bank in one register.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::board::{Board, MapperConfig};
use super::memory::CartMemory;
use super::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// Mapper 66 (GxROM).
#[derive(Debug, Clone)]
pub struct Gxrom {
    prg_bank: u8,
    chr_bank: u8,
    mirroring: Mirroring,
}

impl Gxrom {
    /// Builds the board from the header configuration.
    pub fn new(config: &MapperConfig) -> Self {
        Self {
            prg_bank: 0,
            chr_bank: 0,
            mirroring: config.mirroring,
        }
    }
}

impl Board for Gxrom {
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        match addr {
            0x6000..=0x7FFF => mem.prg_ram_read(usize::from(addr - 0x6000)),
            0x8000..=0xFFFF => Some(mem.prg_read(
                0x8000,
                usize::from(self.prg_bank),
                usize::from(addr - 0x8000),
            )),
            _ => None,
        }
    }

    fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        match addr {
            0x6000..=0x7FFF => mem.prg_ram_write(usize::from(addr - 0x6000), value),
            0x8000..=0xFFFF => {
                self.prg_bank = (value >> 4) & 0x03;
                self.chr_bank = value & 0x03;
            }
            _ => {}
        }
    }

    fn chr_read(&mut self, mem: &mut CartMemory, addr: u16, _kind: FetchKind) -> u8 {
        mem.chr_read(0x2000, usize::from(self.chr_bank), usize::from(addr))
    }

    fn chr_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        mem.chr_write(0x2000, usize::from(self.chr_bank), usize::from(addr), value);
    }

    fn mirroring(&self) -> Mirroring {
        self.mirroring
    }

    fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.prg_bank);
        w.write_u8(self.chr_bank);
    }

    fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.prg_bank = r.read_u8()?;
        self.chr_bank = r.read_u8()?;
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
    fn both_banks_switch() {
        let mut mem = memory();
        let mut b = Gxrom::new(&config(66));
        b.cpu_write(&mut mem, 0x8000, 0x11);
        // 32 KiB PRG bank 1 starts at 16 KiB bank 2.
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(2));
        assert_eq!(b.chr_read(&mut mem, 0, FetchKind::Cpu), 0x81);
    }
}
