//! Mapper 50 (N-32 conversion of Super Mario Bros. 2J): fixed PRG layout
//! with one switchable bank at $C000 and a 12-bit cycle IRQ counter.

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

use super::board::{Board, MapperConfig};
use super::memory::CartMemory;
use super::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// Mapper 50 (SMB2J).
#[derive(Debug, Clone)]
pub struct Mapper50 {
    mirroring: Mirroring,
    bank: u8,
    irq_enabled: bool,
    counter: u16,
    pending: bool,
}

impl Mapper50 {
    /// Builds the board from the header configuration.
    pub fn new(config: &MapperConfig) -> Self {
        Self {
            mirroring: config.mirroring,
            bank: 0,
            irq_enabled: false,
            counter: 0,
            pending: false,
        }
    }
}

impl Board for Mapper50 {
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        let bank = match addr {
            0x6000..=0x7FFF => 15,
            0x8000..=0x9FFF => 8,
            0xA000..=0xBFFF => 9,
            0xC000..=0xDFFF => usize::from(self.bank),
            0xE000..=0xFFFF => 11,
            _ => return None,
        };
        Some(mem.prg_read(0x2000, bank, usize::from(addr & 0x1FFF)))
    }

    fn cpu_write(&mut self, _mem: &mut CartMemory, addr: u16, value: u8) {
        if !(0x4020..=0x5FFF).contains(&addr) {
            return;
        }
        match addr & 0x4120 {
            0x4020 => {
                self.bank = (value & 0x08) | ((value & 0x01) << 2) | ((value & 0x06) >> 1);
            }
            0x4120 => {
                self.irq_enabled = value & 1 != 0;
                if !self.irq_enabled {
                    self.counter = 0;
                    self.pending = false;
                }
            }
            _ => {}
        }
    }

    fn chr_read(&mut self, mem: &mut CartMemory, addr: u16, _kind: FetchKind) -> u8 {
        mem.chr_read(0x2000, 0, usize::from(addr & 0x1FFF))
    }

    fn chr_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        mem.chr_write(0x2000, 0, usize::from(addr & 0x1FFF), value);
    }

    fn mirroring(&self) -> Mirroring {
        self.mirroring
    }

    fn cpu_cycle(&mut self) {
        if self.irq_enabled {
            self.counter = (self.counter + 1) & 0x1FFF;
            if self.counter == 4096 {
                self.pending = true;
            }
        }
    }

    fn irq_pending(&self) -> bool {
        self.pending
    }

    fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.mirroring.to_u8());
        w.write_u8(self.bank);
        w.write_bool(self.irq_enabled);
        w.write_u16(self.counter);
        w.write_bool(self.pending);
    }

    fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.mirroring = Mirroring::from_u8(r.read_u8()?)
            .ok_or_else(|| CoreError::StateCorrupted("Mapper 50 mirroring".into()))?;
        self.bank = r.read_u8()?;
        self.irq_enabled = r.read_bool()?;
        self.counter = r.read_u16()?;
        self.pending = r.read_bool()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Mapper50, CartMemory) {
        let prg: Vec<u8> = (0..16u8).flat_map(|b| vec![b; 0x2000]).collect();
        let cfg = MapperConfig {
            number: 50,
            submapper: 0,
            mirroring: Mirroring::Horizontal,
            prg_rom_len: prg.len(),
            chr_len: 0x2000,
            chr_is_ram: true,
            prg_ram_len: 0,
            battery: false,
        };
        (Mapper50::new(&cfg), CartMemory::new(&prg, &[], 0x2000, 0))
    }

    #[test]
    fn fixed_banks() {
        let (mut m, mut mem) = setup();
        let r = |m: &mut Mapper50, mem: &mut CartMemory, a| m.cpu_read(mem, a).unwrap();
        assert_eq!(
            [0x6000, 0x8000, 0xA000, 0xE000].map(|a| r(&mut m, &mut mem, a)),
            [15, 8, 9, 11]
        );
        assert_eq!(r(&mut m, &mut mem, 0xC000), 0);
    }

    #[test]
    fn bank_bits_are_scrambled() {
        let (mut m, mut mem) = setup();
        for (v, bank) in [(0x01, 4), (0x02, 1), (0x04, 2), (0x08, 8), (0x0F, 15)] {
            m.cpu_write(&mut mem, 0x4020, v);
            assert_eq!(m.cpu_read(&mut mem, 0xC000), Some(bank));
        }
        m.cpu_write(&mut mem, 0x5060, 0x01);
        assert_eq!(m.cpu_read(&mut mem, 0xC000), Some(4));
    }

    #[test]
    fn irq_after_4096_cycles_and_reset_on_disable() {
        let (mut m, mut mem) = setup();
        m.cpu_write(&mut mem, 0x4120, 1);
        for _ in 0..4095 {
            m.cpu_cycle();
        }
        assert!(!m.irq_pending());
        m.cpu_cycle();
        assert!(m.irq_pending());
        m.cpu_cycle();
        assert!(m.irq_pending());
        m.cpu_write(&mut mem, 0x4120, 0);
        assert!(!m.irq_pending());
        m.cpu_write(&mut mem, 0x4120, 1);
        for _ in 0..4095 {
            m.cpu_cycle();
        }
        assert!(!m.irq_pending());
    }

    #[test]
    fn state_round_trip() {
        let (mut m, mut mem) = setup();
        m.cpu_write(&mut mem, 0x4020, 0x05);
        m.cpu_write(&mut mem, 0x4120, 1);
        for _ in 0..100 {
            m.cpu_cycle();
        }
        let mut w = StateWriter::new();
        m.save_state(&mut w);
        let bytes = w.into_bytes();
        let (mut n, _) = setup();
        n.load_state(&mut StateReader::new(&bytes)).unwrap();
        assert_eq!(n.cpu_read(&mut mem, 0xC000), m.cpu_read(&mut mem, 0xC000));
        assert_eq!((n.counter, n.irq_enabled), (100, true));
    }
}
