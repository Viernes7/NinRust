//! Mapper 4 (MMC3 / TxROM): 8 KiB PRG and 1 KiB CHR banking, scanline IRQ
//! clocked by filtered rising edges of PPU A12.

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

use super::board::{Board, MapperConfig};
use super::memory::CartMemory;
use super::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// CPU cycle boundaries A12 must stay low through before a rising edge
/// clocks the counter. A run of N PPU dots contains 3 cycle boundaries when
/// N = 9, so 4 boundaries means more than 9 dots (about 10 PPU clocks, as on
/// hardware). That keeps the 9-dot idle gap between the garbage nametable
/// fetches at the end of a line and the first tile fetch of the next line
/// (background at $1000) from clocking the counter a second time per line.
const A12_LOW_CYCLES: u8 = 4;

/// Mapper 4 (MMC3 / TxROM).
#[derive(Debug, Clone)]
pub struct Mmc3 {
    mirroring: Mirroring,
    four_screen: bool,
    select: u8,
    regs: [u8; 8],
    ram_enabled: bool,
    ram_protect: bool,
    latch: u8,
    counter: u8,
    reload: bool,
    irq_enabled: bool,
    pending: bool,
    last_a12: bool,
    low_cycles: u8,
    /// A sprite-fetch rise already clocked the counter and no background or
    /// CPU access has been seen since. Transient (reset by the next background
    /// fetch, before any sprite phase), so it is not part of the save state;
    /// that keeps existing save states and replays loadable.
    sprite_clocked: bool,
}

impl Mmc3 {
    /// Builds the board from the header configuration.
    pub fn new(config: &MapperConfig) -> Self {
        Self {
            mirroring: config.mirroring,
            four_screen: config.mirroring == Mirroring::FourScreen,
            select: 0,
            regs: [0, 2, 4, 5, 6, 7, 0, 1],
            ram_enabled: true,
            ram_protect: false,
            latch: 0,
            counter: 0,
            reload: false,
            irq_enabled: false,
            pending: false,
            last_a12: false,
            low_cycles: 0,
            sprite_clocked: false,
        }
    }

    fn chr_bank(&self, addr: u16) -> usize {
        let mut slot = usize::from(addr >> 10) & 7;
        if self.select & 0x80 != 0 {
            slot ^= 4;
        }
        let r = |i: usize| usize::from(self.regs[i]);
        match slot {
            0 => r(0) & !1,
            1 => r(0) | 1,
            2 => r(1) & !1,
            3 => r(1) | 1,
            n => r(n - 2),
        }
    }

    fn prg_bank(&self, mem: &CartMemory, addr: u16) -> usize {
        let last = mem.prg_banks(0x2000) - 1;
        let (r6, r7) = (
            usize::from(self.regs[6] & 0x3F),
            usize::from(self.regs[7] & 0x3F),
        );
        let swap = self.select & 0x40 != 0;
        match (addr >> 13) & 3 {
            0 => {
                if swap {
                    last.wrapping_sub(1)
                } else {
                    r6
                }
            }
            1 => r7,
            2 => {
                if swap {
                    r6
                } else {
                    last.wrapping_sub(1)
                }
            }
            _ => last,
        }
    }

    fn clock_counter(&mut self) {
        if self.counter == 0 || self.reload {
            self.counter = self.latch;
            self.reload = false;
        } else {
            self.counter -= 1;
        }
        if self.counter == 0 && self.irq_enabled {
            self.pending = true;
        }
    }
}

impl Board for Mmc3 {
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        match addr {
            0x6000..=0x7FFF if self.ram_enabled => mem.prg_ram_read(usize::from(addr - 0x6000)),
            0x8000..=0xFFFF => {
                let bank = self.prg_bank(mem, addr);
                Some(mem.prg_read(0x2000, bank, usize::from(addr & 0x1FFF)))
            }
            _ => None,
        }
    }

    fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        let odd = addr & 1 != 0;
        match addr {
            0x6000..=0x7FFF => {
                if self.ram_enabled && !self.ram_protect {
                    mem.prg_ram_write(usize::from(addr - 0x6000), value);
                }
            }
            0x8000..=0x9FFF if !odd => self.select = value,
            0x8000..=0x9FFF => self.regs[usize::from(self.select & 7)] = value,
            0xA000..=0xBFFF if !odd => {
                if !self.four_screen {
                    self.mirroring = if value & 1 == 0 {
                        Mirroring::Vertical
                    } else {
                        Mirroring::Horizontal
                    };
                }
            }
            0xA000..=0xBFFF => {
                self.ram_enabled = value & 0x80 != 0;
                self.ram_protect = value & 0x40 != 0;
            }
            0xC000..=0xDFFF if !odd => self.latch = value,
            0xC000..=0xDFFF => {
                self.counter = 0;
                self.reload = true;
            }
            0xE000..=0xFFFF if !odd => {
                self.irq_enabled = false;
                self.pending = false;
            }
            0xE000..=0xFFFF => self.irq_enabled = true,
            _ => {}
        }
    }

    fn chr_read(&mut self, mem: &mut CartMemory, addr: u16, _kind: FetchKind) -> u8 {
        mem.chr_read(0x400, self.chr_bank(addr), usize::from(addr & 0x3FF))
    }

    fn chr_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        mem.chr_write(0x400, self.chr_bank(addr), usize::from(addr & 0x3FF), value);
    }

    fn mirroring(&self) -> Mirroring {
        self.mirroring
    }

    fn notify_address(&mut self, addr: u16) {
        self.notify_fetch(addr, FetchKind::Cpu);
    }

    fn notify_fetch(&mut self, addr: u16, kind: FetchKind) {
        let sprite = kind == FetchKind::Sprite;
        if !sprite {
            self.sprite_clocked = false;
        }
        let a12 = addr & 0x1000 != 0;
        if a12 {
            let rise = !self.last_a12 && self.low_cycles >= A12_LOW_CYCLES;
            // The sprite phase clocks at most once per line: a second rise
            // there (e.g. $0000-table sprites sandwiched between $1000-table
            // ones) is ignored until a background or CPU access.
            if rise && !(sprite && self.sprite_clocked) {
                self.clock_counter();
                self.sprite_clocked = sprite;
            }
            self.low_cycles = 0;
        }
        self.last_a12 = a12;
    }

    fn cpu_cycle(&mut self) {
        if !self.last_a12 {
            self.low_cycles = self.low_cycles.saturating_add(1);
        }
    }

    fn irq_pending(&self) -> bool {
        self.pending
    }

    fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.mirroring.to_u8());
        w.write_bool(self.four_screen);
        w.write_u8(self.select);
        w.write_bytes(&self.regs);
        for flag in [
            self.ram_enabled,
            self.ram_protect,
            self.reload,
            self.irq_enabled,
            self.pending,
            self.last_a12,
        ] {
            w.write_bool(flag);
        }
        w.write_u8(self.latch);
        w.write_u8(self.counter);
        w.write_u8(self.low_cycles);
    }

    fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.mirroring = Mirroring::from_u8(r.read_u8()?)
            .ok_or_else(|| CoreError::StateCorrupted("MMC3 mirroring".into()))?;
        self.four_screen = r.read_bool()?;
        self.select = r.read_u8()?;
        let regs = r.read_bytes(8)?;
        self.regs.copy_from_slice(regs);
        self.ram_enabled = r.read_bool()?;
        self.ram_protect = r.read_bool()?;
        self.reload = r.read_bool()?;
        self.irq_enabled = r.read_bool()?;
        self.pending = r.read_bool()?;
        self.last_a12 = r.read_bool()?;
        self.latch = r.read_u8()?;
        self.counter = r.read_u8()?;
        self.low_cycles = r.read_u8()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
