//! ARM7TDMI CPU core (ARM state complete; Thumb is a separate unit).

mod arm;
pub mod bus;
mod exceptions;
mod psr;
mod registers;
mod shifter;
mod state;
mod thumb;

#[cfg(test)]
mod test_bus;
#[cfg(test)]
mod tests_alu;
#[cfg(test)]
mod tests_mem;
#[cfg(test)]
mod tests_sys;

pub use bus::{Access, CpuBus};
pub use exceptions::Exception;
pub use psr::Mode;

use psr::{FLAG_I, FLAG_T};

/// Outcome of one [`Cpu::step`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepResult {
    /// Ordinary instruction (or exception entry).
    Normal,
    /// A SWI was executed with high-level BIOS emulation; carries the comment byte.
    Swi(u8),
}

/// ARM7TDMI register file, pipeline and state.
#[derive(Clone, Debug)]
pub struct Cpu {
    /// r0-r15 of the current mode. r15 is the visible value while the pipeline is
    /// valid, and the raw branch target while it is not.
    pub(crate) regs: [u32; 16],
    pub(crate) cpsr: u32,
    pub(crate) spsr: [u32; 6],
    pub(crate) bank13: [u32; 6],
    pub(crate) bank14: [u32; 6],
    /// The r8-r12 set not currently visible (user set in FIQ mode, FIQ set otherwise).
    pub(crate) alt_r8_12: [u32; 5],
    pub(crate) pipe: [u32; 2],
    pub(crate) pipeline_valid: bool,
    pub(crate) next_fetch: Access,
    /// When true, SWI does not enter the exception but returns [`StepResult::Swi`].
    pub hle_swi: bool,
}

impl Cpu {
    /// Enable or disable high-level SWI handling.
    pub fn set_hle_swi(&mut self, on: bool) {
        self.hle_swi = on;
    }

    /// Instruction width in bytes for the current state.
    pub(crate) fn width(&self) -> u32 {
        if self.cpsr & FLAG_T != 0 { 2 } else { 4 }
    }

    fn fetch<B: CpuBus>(&self, bus: &mut B, addr: u32, access: Access) -> u32 {
        if self.cpsr & FLAG_T != 0 {
            let a = addr & !1;
            bus.code_fetching(a);
            let v = u32::from(bus.read16(a, access));
            bus.code_fetched(a, v | v << 16);
            v
        } else {
            let a = addr & !3;
            bus.code_fetching(a);
            let v = bus.read32(a, access);
            bus.code_fetched(a, v);
            v
        }
    }

    fn refill<B: CpuBus>(&mut self, bus: &mut B) {
        let target = self.regs[15];
        let w = self.width();
        self.pipe[0] = self.fetch(bus, target, Access::NonSeq);
        self.pipe[1] = self.fetch(bus, target.wrapping_add(w), Access::Seq);
        self.regs[15] = target.wrapping_add(2 * w);
        self.pipeline_valid = true;
        self.next_fetch = Access::Seq;
    }

    /// Write r15 from an instruction: aligns to the current state and flushes the pipeline.
    pub(crate) fn write_pc(&mut self, v: u32) {
        self.regs[15] = v & if self.cpsr & FLAG_T != 0 { !1 } else { !3 };
        self.pipeline_valid = false;
    }

    /// Run one instruction, or take a pending IRQ.
    pub fn step<B: CpuBus>(&mut self, bus: &mut B) -> StepResult {
        if !self.pipeline_valid {
            self.refill(bus);
        }
        if bus.irq_pending() && self.cpsr & FLAG_I == 0 {
            self.enter_exception(Exception::Irq);
            return StepResult::Normal;
        }
        let w = self.width();
        let op = self.pipe[0];
        self.pipe[0] = self.pipe[1];
        self.pipe[1] = self.fetch(bus, self.regs[15], self.next_fetch);
        self.next_fetch = Access::Seq;
        let result = if w == 4 {
            self.execute_arm(bus, op)
        } else {
            self.execute_thumb(bus, op as u16)
        };
        if self.pipeline_valid {
            self.regs[15] = self.regs[15].wrapping_add(w);
        }
        result
    }
}
