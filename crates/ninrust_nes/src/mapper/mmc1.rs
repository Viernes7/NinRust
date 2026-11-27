//! Mapper 1 (MMC1 / SxROM): serial-loaded PRG/CHR banking and mirroring.
//! See <https://www.nesdev.org/wiki/MMC1>.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::board::{Board, MapperConfig};
use super::memory::CartMemory;
use super::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// PRG ROM size that enables the SUROM outer bank (512 KiB).
const SUROM_PRG_LEN: usize = 0x8_0000;

/// Mapper 1 (MMC1 / SxROM).
#[derive(Debug, Clone)]
pub struct Mmc1 {
    shift: u8,
    shift_count: u8,
    control: u8,
    chr0: u8,
    chr1: u8,
    prg: u8,
    /// CPU cycles since the last write (saturating); a write exactly one
    /// cycle after another is ignored.
    cycles_since_write: u8,
    surom: bool,
}

impl Mmc1 {
    /// Builds the board from the header configuration.
    pub fn new(config: &MapperConfig) -> Self {
        Self {
            shift: 0,
            shift_count: 0,
            control: 0x0C,
            chr0: 0,
            chr1: 0,
            prg: 0,
            cycles_since_write: u8::MAX,
            surom: config.prg_rom_len == SUROM_PRG_LEN,
        }
    }

    fn serial_write(&mut self, addr: u16, value: u8) {
        if value & 0x80 != 0 {
            self.shift = 0;
            self.shift_count = 0;
            self.control |= 0x0C;
            return;
        }
        self.shift = (self.shift >> 1) | ((value & 1) << 4);
        self.shift_count += 1;
        if self.shift_count == 5 {
            let data = self.shift;
            match (addr >> 13) & 3 {
                0 => self.control = data,
                1 => self.chr0 = data,
                2 => self.chr1 = data,
                _ => self.prg = data,
            }
            self.shift = 0;
            self.shift_count = 0;
        }
    }

    /// 16 KiB PRG bank numbers for ($8000, $C000).
    fn prg_banks(&self, mem: &CartMemory) -> (usize, usize) {
        let base = if self.surom {
            usize::from((self.chr0 >> 4) & 1) * 16
        } else {
            0
        };
        let last = if self.surom {
            base + 15
        } else {
            mem.prg_banks(0x4000) - 1
        };
        let reg = usize::from(self.prg & 0x0F);
        match (self.control >> 2) & 3 {
            2 => (base, base + reg),
            3 => (base + reg, last),
            _ => (base + (reg & 0x0E), base + (reg & 0x0E) + 1),
        }
    }

    /// 4 KiB CHR bank number for pattern address `addr`.
    fn chr_bank(&self, addr: u16) -> usize {
        let upper = addr >= 0x1000;
        if self.control & 0x10 != 0 {
            usize::from(if upper { self.chr1 } else { self.chr0 })
        } else {
            usize::from(self.chr0 & 0x1E) | usize::from(upper)
        }
    }

    fn ram_enabled(&self) -> bool {
        self.prg & 0x10 == 0
    }
}

impl Board for Mmc1 {
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        match addr {
            0x6000..=0x7FFF if self.ram_enabled() => mem.prg_ram_read(usize::from(addr - 0x6000)),
            0x8000..=0xFFFF => {
                let (low, high) = self.prg_banks(mem);
                let bank = if addr < 0xC000 { low } else { high };
                Some(mem.prg_read(0x4000, bank, usize::from(addr & 0x3FFF)))
            }
            _ => None,
        }
    }

    fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        match addr {
            0x6000..=0x7FFF => {
                if self.ram_enabled() {
                    mem.prg_ram_write(usize::from(addr - 0x6000), value);
                }
            }
            0x8000..=0xFFFF => {
                let consecutive = self.cycles_since_write == 1;
                self.cycles_since_write = 0;
                if !consecutive {
                    self.serial_write(addr, value);
                }
            }
            _ => {}
        }
    }

    fn chr_read(&mut self, mem: &mut CartMemory, addr: u16, _kind: FetchKind) -> u8 {
        mem.chr_read(0x1000, self.chr_bank(addr), usize::from(addr & 0x0FFF))
    }

    fn chr_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        let bank = self.chr_bank(addr);
        mem.chr_write(0x1000, bank, usize::from(addr & 0x0FFF), value);
    }

    fn mirroring(&self) -> Mirroring {
        match self.control & 3 {
            0 => Mirroring::SingleScreenA,
            1 => Mirroring::SingleScreenB,
            2 => Mirroring::Vertical,
            _ => Mirroring::Horizontal,
        }
    }

    fn cpu_cycle(&mut self) {
        self.cycles_since_write = self.cycles_since_write.saturating_add(1);
    }

    fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.shift);
        w.write_u8(self.shift_count);
        w.write_u8(self.control);
        w.write_u8(self.chr0);
        w.write_u8(self.chr1);
        w.write_u8(self.prg);
        w.write_u8(self.cycles_since_write);
    }

    fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.shift = r.read_u8()?;
        self.shift_count = r.read_u8()? % 5;
        self.control = r.read_u8()?;
        self.chr0 = r.read_u8()?;
        self.chr1 = r.read_u8()?;
        self.prg = r.read_u8()?;
        self.cycles_since_write = r.read_u8()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(prg_rom_len: usize) -> MapperConfig {
        MapperConfig {
            number: 1,
            submapper: 0,
            mirroring: Mirroring::Vertical,
            prg_rom_len,
            chr_len: 0x4000,
            chr_is_ram: false,
            prg_ram_len: 0x2000,
            battery: false,
        }
    }

    /// PRG bank n (16 KiB) holds n; CHR 4 KiB bank n holds 0x40 + n.
    fn memory(prg_banks: usize) -> CartMemory {
        let prg: Vec<u8> = (0..prg_banks * 0x4000)
            .map(|i| (i / 0x4000) as u8)
            .collect();
        let chr: Vec<u8> = (0..0x4000usize)
            .map(|i| 0x40 + (i / 0x1000) as u8)
            .collect();
        CartMemory::new(&prg, &chr, 0, 0x2000)
    }

    /// Five serial writes with a cycle gap between each.
    fn load(b: &mut Mmc1, mem: &mut CartMemory, addr: u16, value: u8) {
        for i in 0..5 {
            b.cpu_write(mem, addr, (value >> i) & 1);
            b.cpu_cycle();
            b.cpu_cycle();
        }
    }

    #[test]
    fn five_writes_load_a_register() {
        let mut mem = memory(8);
        let mut b = Mmc1::new(&config(8 * 0x4000));
        load(&mut b, &mut mem, 0xE000, 3);
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(3));
        assert_eq!(b.cpu_read(&mut mem, 0xC000), Some(7));
    }

    #[test]
    fn reset_bit_clears_shift_and_sets_prg_mode() {
        let mut mem = memory(8);
        let mut b = Mmc1::new(&config(8 * 0x4000));
        load(&mut b, &mut mem, 0x8000, 0x00); // control 0: 32 KiB mode, single screen A
        assert_eq!(b.mirroring(), Mirroring::SingleScreenA);
        b.cpu_write(&mut mem, 0xE000, 1);
        b.cpu_cycle();
        b.cpu_cycle();
        b.cpu_write(&mut mem, 0x8000, 0x80);
        b.cpu_cycle();
        b.cpu_cycle();
        assert_eq!(b.control & 0x0C, 0x0C);
        load(&mut b, &mut mem, 0xE000, 2);
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(2));
    }

    #[test]
    fn write_on_the_next_cycle_is_ignored() {
        let mut mem = memory(8);
        let mut b = Mmc1::new(&config(8 * 0x4000));
        b.cpu_write(&mut mem, 0xE000, 1);
        b.cpu_cycle();
        b.cpu_write(&mut mem, 0xE000, 1); // ignored
        assert_eq!(b.shift_count, 1);
        b.cpu_cycle();
        b.cpu_cycle();
        b.cpu_write(&mut mem, 0xE000, 1);
        assert_eq!(b.shift_count, 2);
    }

    #[test]
    fn prg_modes() {
        let mut mem = memory(8);
        let mut b = Mmc1::new(&config(8 * 0x4000));
        load(&mut b, &mut mem, 0xE000, 5);
        load(&mut b, &mut mem, 0x8000, 0x00); // 32 KiB, ignores low bit
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(4));
        assert_eq!(b.cpu_read(&mut mem, 0xC000), Some(5));
        load(&mut b, &mut mem, 0x8000, 0x08); // first bank fixed
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(0));
        assert_eq!(b.cpu_read(&mut mem, 0xC000), Some(5));
        load(&mut b, &mut mem, 0x8000, 0x0C); // last bank fixed
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(5));
        assert_eq!(b.cpu_read(&mut mem, 0xC000), Some(7));
    }

    #[test]
    fn chr_modes_and_mirroring() {
        let mut mem = memory(2);
        let mut b = Mmc1::new(&config(2 * 0x4000));
        load(&mut b, &mut mem, 0xA000, 3);
        load(&mut b, &mut mem, 0xC000, 2);
        // 8 KiB mode: bank 3 ignores its low bit -> 4 KiB banks 2 and 3.
        assert_eq!(b.chr_read(&mut mem, 0x0000, FetchKind::Cpu), 0x42);
        assert_eq!(b.chr_read(&mut mem, 0x1000, FetchKind::Cpu), 0x43);
        load(&mut b, &mut mem, 0x8000, 0x1F); // 4 KiB mode, horizontal
        assert_eq!(b.chr_read(&mut mem, 0x0000, FetchKind::Cpu), 0x43);
        assert_eq!(b.chr_read(&mut mem, 0x1000, FetchKind::Cpu), 0x42);
        assert_eq!(b.mirroring(), Mirroring::Horizontal);
        for (value, expected) in [
            (0x10, Mirroring::SingleScreenA),
            (0x11, Mirroring::SingleScreenB),
            (0x12, Mirroring::Vertical),
        ] {
            load(&mut b, &mut mem, 0x8000, value);
            assert_eq!(b.mirroring(), expected);
        }
    }

    #[test]
    fn prg_ram_can_be_disabled() {
        let mut mem = memory(2);
        let mut b = Mmc1::new(&config(2 * 0x4000));
        b.cpu_write(&mut mem, 0x6000, 9);
        assert_eq!(b.cpu_read(&mut mem, 0x6000), Some(9));
        load(&mut b, &mut mem, 0xE000, 0x10);
        assert_eq!(b.cpu_read(&mut mem, 0x6000), None);
        b.cpu_write(&mut mem, 0x6000, 1);
        load(&mut b, &mut mem, 0xE000, 0x00);
        assert_eq!(b.cpu_read(&mut mem, 0x6000), Some(9));
    }

    #[test]
    fn surom_outer_bank_selects_prg_half() {
        let mut mem = memory(32);
        let mut b = Mmc1::new(&config(SUROM_PRG_LEN));
        load(&mut b, &mut mem, 0xE000, 2);
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(2));
        assert_eq!(b.cpu_read(&mut mem, 0xC000), Some(15));
        load(&mut b, &mut mem, 0xA000, 0x10);
        assert_eq!(b.cpu_read(&mut mem, 0x8000), Some(18));
        assert_eq!(b.cpu_read(&mut mem, 0xC000), Some(31));
    }

    #[test]
    fn state_round_trip() {
        let mut mem = memory(8);
        let mut b = Mmc1::new(&config(8 * 0x4000));
        load(&mut b, &mut mem, 0xE000, 3);
        let mut w = StateWriter::new();
        b.save_state(&mut w);
        let bytes = w.into_bytes();
        let mut c = Mmc1::new(&config(8 * 0x4000));
        c.load_state(&mut StateReader::new(&bytes)).expect("loads");
        assert_eq!(c.cpu_read(&mut mem, 0x8000), Some(3));
    }
}
