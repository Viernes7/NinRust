//! `CpuBus` implementation: access timing, mapping and register side effects.

use super::Bus;
use super::view::View;
use crate::cpu::bus::CpuBus;

/// MCLK for a slow access, fast access and the special `$4000-$41FF` range.
const SLOW: u32 = 8;
const FAST: u32 = 6;
const JOYPAD: u32 = 12;

/// Access cost in MCLK of a 24-bit address (T2).
pub(super) fn access_cost(addr: u32, fast_rom: bool) -> u32 {
    let bank = (addr >> 16) as u8;
    let off = addr as u16;
    match bank {
        0x40..=0x7F => SLOW,
        0xC0..=0xFF => {
            if fast_rom {
                FAST
            } else {
                SLOW
            }
        }
        _ => match off {
            0..=0x1FFF => SLOW,
            0x2000..=0x3FFF => FAST,
            0x4000..=0x41FF => JOYPAD,
            0x4200..=0x5FFF => FAST,
            0x6000..=0x7FFF => SLOW,
            _ => {
                if bank >= 0x80 && fast_rom {
                    FAST
                } else {
                    SLOW
                }
            }
        },
    }
}

/// True for the low-bank APU port window `$2140-$217F`.
fn is_apu_port(addr: u32) -> bool {
    let bank = (addr >> 16) as u8;
    bank & 0x7F < 0x40 && (0x2140..=0x217F).contains(&(addr as u16))
}

/// True for `$4300-$437F` in the system banks.
fn is_dma_reg(addr: u32) -> bool {
    let bank = (addr >> 16) as u8;
    bank & 0x7F < 0x40 && (0x4300..=0x437F).contains(&(addr as u16))
}

impl CpuBus for Bus {
    fn read(&mut self, addr: u32) -> u8 {
        let addr = addr & 0xFF_FFFF;
        self.add_time(access_cost(addr, self.io.fast_rom()));
        if is_apu_port(addr) {
            self.catch_up_apu();
        }
        let value = if is_dma_reg(addr) {
            self.dma.read_reg(addr as u16)
        } else {
            self.view().read(addr, false)
        };
        self.mdr = value;
        value
    }

    fn write(&mut self, addr: u32, value: u8) {
        let addr = addr & 0xFF_FFFF;
        self.add_time(access_cost(addr, self.io.fast_rom()));
        self.mdr = value;
        if is_apu_port(addr) {
            self.catch_up_apu();
        }
        if is_dma_reg(addr) {
            self.dma.write_reg(addr as u16, value);
            return;
        }
        self.view().write(addr, value, false);
        if (addr >> 16) as u8 & 0x7F >= 0x40 {
            return;
        }
        match addr as u16 {
            0x4201 => {
                if self.io.take_hv_latch_request() {
                    let (h, v) = (self.h_counter(), self.line);
                    self.ppu.latch_hv(h, v);
                }
            }
            0x420B => self.run_general_dma(),
            0x420C => self.dma.set_hdma_enable(self.io.hdmaen()),
            _ => {}
        }
    }

    fn idle(&mut self) {
        self.add_time(FAST);
    }

    fn nmi_pending(&mut self) -> bool {
        self.io.nmi_edge()
    }

    fn irq_line(&self) -> bool {
        self.io.irq_line()
    }
}

impl Bus {
    /// Builds the device view used by the memory map.
    fn view(&mut self) -> View<'_> {
        self.split().0
    }

    /// Runs the pending general-purpose DMA and charges its time.
    fn run_general_dma(&mut self) {
        let mask = self.io.take_mdmaen();
        if mask == 0 {
            return;
        }
        self.catch_up_apu();
        let (mut view, dma) = self.split();
        let mclk = dma.run_gdma(mask, &mut view);
        self.add_time(mclk);
    }
}
