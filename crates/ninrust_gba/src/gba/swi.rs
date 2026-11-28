//! High-level BIOS calls: dispatch of the SWIs returned by the CPU.

use super::{Gba, ROM_ENTRY};
use crate::bus::BIOS_LATCH_SWI;
use crate::cpu::Exception;
use crate::hle_bios::{SwiOutcome, execute_swi, stub};

const EWRAM_ENTRY: u32 = 0x0200_0000;
const FLAG_ADDR: u32 = 0x0300_7FFA;

impl Gba {
    /// Handles SWI `n` just executed by the CPU (its pc is already past the SWI).
    pub(super) fn handle_swi(&mut self, n: u8) {
        if let Some(entry) = stub::stub_entry(n).filter(|_| stub::swi_needs_stub(n)) {
            // Rewind to the SWI so the exception's link register is the return address.
            let w = if self.cpu.in_thumb() { 2 } else { 4 };
            let swi_addr = self.cpu.pc().wrapping_sub(w);
            if self.cpu.in_thumb() {
                self.cpu.set_pc_thumb(swi_addr);
            } else {
                self.cpu.set_pc_arm(swi_addr);
            }
            self.cpu.enter_exception(Exception::Swi);
            self.cpu.set_pc_arm(entry);
            return;
        }
        self.bus.set_bios_latch(BIOS_LATCH_SWI);
        match execute_swi(n, &mut self.cpu, &mut self.bus) {
            SwiOutcome::Done { cycles } => self.bus.tick(cycles),
            SwiOutcome::Halt | SwiOutcome::Stop => self.bus.set_halted(true),
            SwiOutcome::SoftReset => self.soft_reset(),
            SwiOutcome::NeedsStub | SwiOutcome::Unknown => {}
        }
    }

    fn soft_reset(&mut self) {
        let to_ewram = self.bus.rd8_untimed(FLAG_ADDR) != 0;
        for addr in (0x0300_7E00..0x0300_8000).step_by(4) {
            self.bus.wr32_untimed(addr, 0);
        }
        self.cpu
            .boot_to_rom(if to_ewram { EWRAM_ENTRY } else { ROM_ENTRY });
    }
}
