//! BRK, IRQ and NMI sequences (with NMI hijacking).

use super::bus::CpuBus;
use super::{Cpu, FLAG_B, FLAG_I, FLAG_U, Pending};

impl Cpu {
    /// Runs the 7-cycle interrupt sequence. `None` is BRK (the opcode has
    /// already been fetched).
    pub(super) fn interrupt_sequence<B: CpuBus>(&mut self, bus: &mut B, kind: Option<Pending>) {
        let pushed_flags = if kind.is_none() {
            self.fetch(bus);
            FLAG_B | FLAG_U
        } else {
            self.rd(bus, self.regs.pc);
            self.rd(bus, self.regs.pc);
            FLAG_U
        };
        let pc = self.regs.pc;
        self.push(bus, (pc >> 8) as u8);
        self.push(bus, pc as u8);
        let p = (self.regs.p & !FLAG_B) | pushed_flags;
        self.push(bus, p);
        let nmi = kind == Some(Pending::Nmi) || bus.interrupts().nmi;
        let vector = if nmi {
            bus.acknowledge_nmi();
            0xFFFA
        } else {
            0xFFFE
        };
        self.regs.p |= FLAG_I;
        self.regs.pc = self.read_vector(bus, vector);
    }
}
