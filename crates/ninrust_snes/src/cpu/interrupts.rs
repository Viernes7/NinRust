//! Interrupt entry sequences (NMI, IRQ, BRK, COP) and the per-step interrupt check.

use super::bus::CpuBus;
use super::regs::{Cpu, FLAG_D, FLAG_I};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Hw {
    Nmi,
    Irq,
}

impl Cpu {
    /// Pushes the return state and jumps through a vector (bank 0).
    fn enter<B: CpuBus>(&mut self, bus: &mut B, native: u16, emu: u16, brk: bool) {
        if !self.r.e {
            let pb = self.r.pb;
            self.push(bus, pb);
        }
        let pc = self.r.pc;
        self.push16(bus, pc);
        let mut p = self.r.p;
        if self.r.e {
            p = if brk { p | 0x10 } else { p & !0x10 };
        }
        self.push(bus, p);
        self.r.p = (self.r.p | FLAG_I) & !FLAG_D;
        self.r.pb = 0;
        let v = u32::from(if self.r.e { emu } else { native });
        let lo = bus.read(v);
        let hi = bus.read(v + 1);
        self.r.pc = u16::from_le_bytes([lo, hi]);
    }

    /// Hardware interrupt: two internal cycles, then the push/vector sequence.
    pub(super) fn hw_interrupt<B: CpuBus>(&mut self, bus: &mut B, kind: Hw) {
        bus.idle();
        bus.idle();
        match kind {
            Hw::Nmi => self.enter(bus, 0xFFEA, 0xFFFA, false),
            Hw::Irq => self.enter(bus, 0xFFEE, 0xFFFE, false),
        }
    }

    /// BRK (`cop = false`) or COP: the opcode is already fetched, then the signature byte.
    pub(super) fn soft_interrupt<B: CpuBus>(&mut self, bus: &mut B, cop: bool) {
        self.fetch(bus);
        if cop {
            self.enter(bus, 0xFFE4, 0xFFF4, true);
        } else {
            self.enter(bus, 0xFFE6, 0xFFFE, true);
        }
    }
}
