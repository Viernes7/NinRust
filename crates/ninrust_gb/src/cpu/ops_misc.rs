//! HALT, STOP and illegal opcodes.

use super::{Cpu, CpuBus};

impl Cpu {
    /// HALT; with IME=0 and a pending interrupt the HALT bug triggers instead.
    pub(super) fn halt<B: CpuBus>(&mut self, bus: &mut B) {
        if !self.ime && bus.pending_interrupts() != 0 {
            self.halt_bug = true;
        } else {
            self.halted = true;
        }
    }

    /// STOP: consumes the operand byte and acts as NOP on DMG.
    pub(super) fn stop<B: CpuBus>(&mut self, bus: &mut B) {
        let _ = self.fetch8(bus);
    }

    /// Illegal opcode: the CPU hangs until reset.
    pub(super) fn lock(&mut self) {
        self.locked = true;
    }
}
