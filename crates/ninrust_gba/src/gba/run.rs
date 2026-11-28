//! The frame loop: CPU, DMA, halt handling and device clocking.

use super::{FRAME_CYCLES, Gba};
use crate::cpu::StepResult;
use crate::ppu::{HBLANK_START, LINE_CYCLES};

impl Gba {
    /// Runs until the PPU finishes a frame (or a safety limit of two frames).
    pub(super) fn run_until_frame(&mut self) {
        let start = self.bus.total_cycles();
        loop {
            if self.bus.dma().pending() {
                self.bus.run_dma();
            } else if self.bus.halted() {
                if self.bus.irq().wake() {
                    self.bus.set_halted(false);
                } else {
                    let lc = self.bus.ppu().line_cycle();
                    let next = if lc < HBLANK_START {
                        HBLANK_START - lc
                    } else {
                        LINE_CYCLES - lc
                    };
                    self.bus.tick(next.clamp(1, 64));
                }
            } else {
                if self.bus.irq().pending() && self.cpu.cpsr() & 0x80 == 0 {
                    self.bus.note_irq_entry();
                }
                let result = self.cpu.step(&mut self.bus);
                self.bus.sync();
                if let StepResult::Swi(n) = result {
                    self.handle_swi(n);
                }
            }
            if self.bus.take_frame_done() || self.bus.total_cycles() - start > 2 * FRAME_CYCLES {
                break;
            }
        }
    }
}
