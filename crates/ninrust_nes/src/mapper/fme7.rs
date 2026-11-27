//! Mapper 69 (Sunsoft FME-7 / 5A): command/parameter banking and a CPU
//! cycle IRQ counter. The 5B expansion audio is ignored.

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

use super::board::{Board, MapperConfig};
use super::memory::CartMemory;
use super::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// Mapper 69 (Sunsoft FME-7).
#[derive(Debug, Clone)]
pub struct Fme7 {
    mirroring: Mirroring,
    command: u8,
    chr: [u8; 8],
    work: u8,
    prg: [u8; 3],
    irq_ctrl: u8,
    counter: u16,
    pending: bool,
}

impl Fme7 {
    /// Builds the board from the header configuration.
    pub fn new(config: &MapperConfig) -> Self {
        Self {
            mirroring: config.mirroring,
            command: 0,
            chr: [0; 8],
            work: 0,
            prg: [0; 3],
            irq_ctrl: 0,
            counter: 0,
            pending: false,
        }
    }

    fn write_param(&mut self, value: u8) {
        match self.command {
            0..=7 => self.chr[usize::from(self.command)] = value,
            8 => self.work = value,
            9..=0xB => self.prg[usize::from(self.command - 9)] = value & 0x3F,
            0xC => {
                self.mirroring = match value & 3 {
                    0 => Mirroring::Vertical,
                    1 => Mirroring::Horizontal,
                    2 => Mirroring::SingleScreenA,
                    _ => Mirroring::SingleScreenB,
                };
            }
            0xD => {
                self.irq_ctrl = value & 0x81;
                self.pending = false;
            }
            0xE => self.counter = (self.counter & 0xFF00) | u16::from(value),
            0xF => self.counter = (self.counter & 0x00FF) | (u16::from(value) << 8),
            _ => {}
        }
    }
}

impl Board for Fme7 {
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        match addr {
            0x6000..=0x7FFF if self.work & 0x40 != 0 => {
                if self.work & 0x80 != 0 {
                    mem.prg_ram_read(usize::from(addr - 0x6000))
                } else {
                    None
                }
            }
            0x6000..=0x7FFF => Some(mem.prg_read(
                0x2000,
                usize::from(self.work & 0x3F),
                usize::from(addr & 0x1FFF),
            )),
            0x8000..=0xFFFF => {
                let slot = usize::from((addr >> 13) & 3);
                let bank = match self.prg.get(slot) {
                    Some(&b) => usize::from(b),
                    None => mem.prg_banks(0x2000) - 1,
                };
                Some(mem.prg_read(0x2000, bank, usize::from(addr & 0x1FFF)))
            }
            _ => None,
        }
    }

    fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        match addr {
            0x6000..=0x7FFF if self.work & 0xC0 == 0xC0 => {
                mem.prg_ram_write(usize::from(addr - 0x6000), value);
            }
            0x8000..=0x9FFF => self.command = value & 0x0F,
            0xA000..=0xBFFF => self.write_param(value),
            _ => {}
        }
    }

    fn chr_read(&mut self, mem: &mut CartMemory, addr: u16, _kind: FetchKind) -> u8 {
        let bank = usize::from(self.chr[usize::from(addr >> 10) & 7]);
        mem.chr_read(0x400, bank, usize::from(addr & 0x3FF))
    }

    fn chr_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        let bank = usize::from(self.chr[usize::from(addr >> 10) & 7]);
        mem.chr_write(0x400, bank, usize::from(addr & 0x3FF), value);
    }

    fn mirroring(&self) -> Mirroring {
        self.mirroring
    }

    fn cpu_cycle(&mut self) {
        if self.irq_ctrl & 0x80 != 0 {
            self.counter = self.counter.wrapping_sub(1);
            if self.counter == 0xFFFF && self.irq_ctrl & 1 != 0 {
                self.pending = true;
            }
        }
    }

    fn irq_pending(&self) -> bool {
        self.pending
    }

    fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.mirroring.to_u8());
        w.write_u8(self.command);
        w.write_bytes(&self.chr);
        w.write_u8(self.work);
        w.write_bytes(&self.prg);
        w.write_u8(self.irq_ctrl);
        w.write_u16(self.counter);
        w.write_bool(self.pending);
    }

    fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.mirroring = Mirroring::from_u8(r.read_u8()?)
            .ok_or_else(|| CoreError::StateCorrupted("FME-7 mirroring".into()))?;
        self.command = r.read_u8()?;
        self.chr.copy_from_slice(r.read_bytes(8)?);
        self.work = r.read_u8()?;
        self.prg.copy_from_slice(r.read_bytes(3)?);
        self.irq_ctrl = r.read_u8()?;
        self.counter = r.read_u16()?;
        self.pending = r.read_bool()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Fme7, CartMemory) {
        let prg: Vec<u8> = (0..16u8).flat_map(|b| vec![b; 0x2000]).collect();
        let chr: Vec<u8> = (0..=255u8).flat_map(|b| vec![b; 0x400]).collect();
        let cfg = MapperConfig {
            number: 69,
            submapper: 0,
            mirroring: Mirroring::Vertical,
            prg_rom_len: prg.len(),
            chr_len: chr.len(),
            chr_is_ram: false,
            prg_ram_len: 0x2000,
            battery: false,
        };
        (Fme7::new(&cfg), CartMemory::new(&prg, &chr, 0, 0x2000))
    }

    fn cmd(m: &mut Fme7, mem: &mut CartMemory, c: u8, v: u8) {
        m.cpu_write(mem, 0x8000, c);
        m.cpu_write(mem, 0xA000, v);
    }

    #[test]
    fn command_parameter_banking() {
        let (mut m, mut mem) = setup();
        cmd(&mut m, &mut mem, 3, 0x42);
        cmd(&mut m, &mut mem, 9, 5);
        cmd(&mut m, &mut mem, 0xA, 6);
        cmd(&mut m, &mut mem, 0xB, 7);
        assert_eq!(m.chr_read(&mut mem, 0x0C00, FetchKind::Background), 0x42);
        let r = |m: &mut Fme7, mem: &mut CartMemory, a| m.cpu_read(mem, a).unwrap();
        assert_eq!(
            [0x8000, 0xA000, 0xC000, 0xE000].map(|a| r(&mut m, &mut mem, a)),
            [5, 6, 7, 15]
        );
    }

    #[test]
    fn work_window_ram_vs_rom() {
        let (mut m, mut mem) = setup();
        cmd(&mut m, &mut mem, 8, 0x03);
        assert_eq!(m.cpu_read(&mut mem, 0x6000), Some(3));
        cmd(&mut m, &mut mem, 8, 0x40);
        assert_eq!(m.cpu_read(&mut mem, 0x6000), None);
        cmd(&mut m, &mut mem, 8, 0xC0);
        m.cpu_write(&mut mem, 0x6010, 0x77);
        assert_eq!(m.cpu_read(&mut mem, 0x6010), Some(0x77));
        cmd(&mut m, &mut mem, 8, 0x40);
        m.cpu_write(&mut mem, 0x6010, 0x11);
        cmd(&mut m, &mut mem, 8, 0xC0);
        assert_eq!(m.cpu_read(&mut mem, 0x6010), Some(0x77));
    }

    #[test]
    fn mirroring_command() {
        let (mut m, mut mem) = setup();
        for (v, e) in [
            (0, Mirroring::Vertical),
            (1, Mirroring::Horizontal),
            (2, Mirroring::SingleScreenA),
            (3, Mirroring::SingleScreenB),
        ] {
            cmd(&mut m, &mut mem, 0xC, v);
            assert_eq!(m.mirroring(), e);
        }
    }

    #[test]
    fn irq_after_counter_wrap_and_acknowledge() {
        let (mut m, mut mem) = setup();
        cmd(&mut m, &mut mem, 0xE, 2);
        cmd(&mut m, &mut mem, 0xF, 0);
        cmd(&mut m, &mut mem, 0xD, 0x81);
        for _ in 0..2 {
            m.cpu_cycle();
        }
        assert!(!m.irq_pending());
        m.cpu_cycle();
        assert!(m.irq_pending());
        cmd(&mut m, &mut mem, 0xD, 0x81);
        assert!(!m.irq_pending());
    }

    #[test]
    fn state_round_trip() {
        let (mut m, mut mem) = setup();
        cmd(&mut m, &mut mem, 1, 9);
        cmd(&mut m, &mut mem, 9, 4);
        cmd(&mut m, &mut mem, 0xC, 2);
        cmd(&mut m, &mut mem, 0xD, 0x81);
        m.cpu_cycle();
        let mut w = StateWriter::new();
        m.save_state(&mut w);
        let bytes = w.into_bytes();
        let (mut n, _) = setup();
        n.load_state(&mut StateReader::new(&bytes)).unwrap();
        assert_eq!(n.mirroring(), Mirroring::SingleScreenA);
        assert_eq!(n.cpu_read(&mut mem, 0x8000), Some(4));
        assert_eq!(n.chr_read(&mut mem, 0x0400, FetchKind::Background), 9);
        assert_eq!(n.counter, m.counter);
        assert_eq!(n.irq_ctrl, 0x81);
    }
}
