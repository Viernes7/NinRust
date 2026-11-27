//! Mapper 3 (CNROM): fixed PRG as NROM, switchable 8 KiB CHR bank.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::board::{Board, MapperConfig};
use super::memory::CartMemory;
use super::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// Mapper 3 (CNROM).
#[derive(Debug, Clone)]
pub struct Cnrom {
    chr_bank: u8,
    mirroring: Mirroring,
}

impl Cnrom {
    /// Builds the board from the header configuration.
    pub fn new(config: &MapperConfig) -> Self {
        Self {
            chr_bank: 0,
            mirroring: config.mirroring,
        }
    }
}

impl Board for Cnrom {
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        match addr {
            0x6000..=0x7FFF => mem.prg_ram_read(usize::from(addr - 0x6000)),
            0x8000..=0xFFFF => Some(mem.prg_read(0x8000, 0, usize::from(addr - 0x8000))),
            _ => None,
        }
    }

    fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        match addr {
            0x6000..=0x7FFF => mem.prg_ram_write(usize::from(addr - 0x6000), value),
            0x8000..=0xFFFF => self.chr_bank = value,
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
        w.write_u8(self.chr_bank);
    }

    fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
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
    fn chr_bank_switches_and_prg_is_fixed() {
        let mut mem = memory();
        let mut b = Cnrom::new(&config(3));
        assert_eq!(b.chr_read(&mut mem, 0, FetchKind::Cpu), 0x80);
        b.cpu_write(&mut mem, 0x8000, 2);
        assert_eq!(b.chr_read(&mut mem, 0x1FFF, FetchKind::Cpu), 0x82);
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(0));
        let mut w = StateWriter::new();
        b.save_state(&mut w);
        let bytes = w.into_bytes();
        let mut c = Cnrom::new(&config(3));
        c.load_state(&mut StateReader::new(&bytes)).expect("loads");
        assert_eq!(c.chr_read(&mut mem, 0, FetchKind::Cpu), 0x82);
    }
}
