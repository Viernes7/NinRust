//! HALT, STOP and illegal opcodes.

use super::{Cpu, CpuBus};

impl Cpu {
    /// HALT. With IME=0 and a pending interrupt the HALT bug triggers instead.
    /// Directly after EI, IME is about to turn on: a pending interrupt is then
    /// dispatched at once and HALT is re-executed after the handler returns,
    /// so the return address is the HALT opcode itself (no HALT bug).
    pub(super) fn halt<B: CpuBus>(&mut self, bus: &mut B) {
        let pending = bus.pending_interrupts() != 0;
        if self.ime_pending && pending {
            self.regs.pc = self.regs.pc.wrapping_sub(1);
        } else if !self.ime && pending {
            self.halt_bug = true;
        } else {
            self.halted = true;
        }
    }

    /// STOP: consumes the operand byte, then requests a CGB speed switch (NOP if none armed).
    pub(super) fn stop<B: CpuBus>(&mut self, bus: &mut B) {
        let _ = self.fetch8(bus);
        let _ = bus.speed_switch();
    }

    /// Illegal opcode: the CPU hangs until reset.
    pub(super) fn lock(&mut self) {
        self.locked = true;
    }
}
