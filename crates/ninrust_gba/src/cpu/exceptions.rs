//! Exception entry.

use super::psr::{FLAG_F, FLAG_I, FLAG_T};
use super::{Cpu, psr::bank_index};

/// Exception kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exception {
    /// Reset (vector 0x00).
    Reset,
    /// Undefined instruction (0x04).
    Undefined,
    /// Software interrupt (0x08).
    Swi,
    /// Prefetch abort (0x0C).
    PrefetchAbort,
    /// Data abort (0x10).
    DataAbort,
    /// IRQ (0x18).
    Irq,
    /// FIQ (0x1C).
    Fiq,
}

impl Cpu {
    /// Enter an exception. Link register offsets are relative to the instruction
    /// at `executing_pc()` (the one running, or the next one when called between steps).
    pub fn enter_exception(&mut self, kind: Exception) {
        let exec = self.executing_pc();
        let w = if self.in_thumb() { 2 } else { 4 };
        let (mode, vector, lr, mask) = match kind {
            Exception::Reset => (0x13, 0x00, exec.wrapping_add(4), FLAG_I | FLAG_F),
            Exception::Undefined => (0x1B, 0x04, exec.wrapping_add(w), FLAG_I),
            Exception::Swi => (0x13, 0x08, exec.wrapping_add(w), FLAG_I),
            Exception::PrefetchAbort => (0x17, 0x0C, exec.wrapping_add(4), FLAG_I),
            Exception::DataAbort => (0x17, 0x10, exec.wrapping_add(8), FLAG_I),
            Exception::Irq => (0x12, 0x18, exec.wrapping_add(4), FLAG_I),
            Exception::Fiq => (0x11, 0x1C, exec.wrapping_add(4), FLAG_I | FLAG_F),
        };
        let old = self.cpsr;
        self.switch_mode(mode);
        self.spsr[bank_index(mode)] = old;
        self.regs[14] = lr;
        self.cpsr = (self.cpsr & !FLAG_T) | mask;
        self.regs[15] = vector;
        self.pipeline_valid = false;
    }
}
