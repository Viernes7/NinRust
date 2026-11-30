//! Motorola 68000 CPU, executed instruction by instruction.
//!
//! Cycle accounting: every bus access costs 4 cycles and instructions add the
//! internal cycles listed in the User's Manual, so `step` returns the same
//! totals as the manual tables.

mod access;
pub mod bus;
mod decode;
mod ea;
mod exceptions;
mod ops_arith;
mod ops_bcd;
mod ops_bit;
mod ops_flow;
mod ops_logic;
mod ops_move;
mod ops_shift;
mod ops_system;
mod sr;
mod state;
pub mod test_bus;

#[cfg(test)]
mod tests_arith;
#[cfg(test)]
mod tests_flow;
#[cfg(test)]
mod tests_misc;
#[cfg(test)]
mod tests_shift;

pub use bus::M68kBus;
use sr::{S_BIT, T_BIT};

pub(crate) type Bus<'a> = &'a mut dyn M68kBus;

/// Odd-address access recorded until the instruction ends.
#[derive(Clone, Copy)]
pub(crate) struct Fault {
    addr: u32,
    read: bool,
    program: bool,
    /// PC value stacked in the exception frame.
    pc: u32,
    /// Cycles consumed when the fault happened.
    cyc: u32,
}

/// Exception requested by an instruction.
#[derive(Clone, Copy)]
pub(crate) struct Pending {
    vec: u32,
    pc: u32,
    idle: u32,
}

/// Motorola 68000 processor.
pub struct M68k {
    d: [u32; 8],
    a: [u32; 7],
    usp: u32,
    ssp: u32,
    pc: u32,
    sr: u16,
    stopped: bool,
    halted: bool,
    cyc: u32,
    pc_start: u32,
    ir: u16,
    fault: Option<Fault>,
    pending: Option<Pending>,
    /// Last auto-increment/decrement: register, original value, kind (0 post, 1 pre, 2 pre long).
    side: Option<(usize, u32, u8)>,
    /// Compatibility: Line-A/Line-F opcodes run as the `Bcc` with the same low 12 bits.
    line_ops_as_branch: bool,
}

impl Default for M68k {
    fn default() -> Self {
        Self::new()
    }
}

impl M68k {
    /// Creates a CPU in the reset state (supervisor, IPL 7).
    pub fn new() -> Self {
        Self {
            d: [0; 8],
            a: [0; 7],
            usp: 0,
            ssp: 0,
            pc: 0,
            sr: 0x2700,
            stopped: false,
            halted: false,
            cyc: 0,
            pc_start: 0,
            ir: 0,
            fault: None,
            pending: None,
            side: None,
            line_ops_as_branch: false,
        }
    }

    /// Enables the DS-collection compatibility mode: opcodes `$Axxx`/`$Fxxx` execute as
    /// `$6xxx` (Bcc/BRA/BSR) instead of raising the Line-A/Line-F exceptions.
    pub fn set_line_ops_as_branch(&mut self, on: bool) {
        self.line_ops_as_branch = on;
    }

    /// True when the Line-A/Line-F compatibility mode is on.
    pub fn line_ops_as_branch(&self) -> bool {
        self.line_ops_as_branch
    }

    /// Performs a reset: loads SSP and PC from vectors 0 and 1.
    pub fn reset(&mut self, bus: &mut dyn M68kBus) {
        self.sr = 0x2700;
        self.stopped = false;
        self.halted = false;
        self.fault = None;
        self.pending = None;
        self.ssp = (u32::from(bus.read16(0)) << 16) | u32::from(bus.read16(2));
        self.pc = (u32::from(bus.read16(4)) << 16) | u32::from(bus.read16(6));
    }

    /// Data register `n`.
    pub fn d(&self, n: usize) -> u32 {
        self.d[n & 7]
    }

    /// Address register `n` (A7 is the active stack pointer).
    pub fn a(&self, n: usize) -> u32 {
        self.ar(n & 7)
    }

    /// Sets data register `n`.
    pub fn set_d(&mut self, n: usize, v: u32) {
        self.d[n & 7] = v;
    }

    /// Sets address register `n`.
    pub fn set_a(&mut self, n: usize, v: u32) {
        self.set_ar(n & 7, v);
    }

    /// Program counter.
    pub fn pc(&self) -> u32 {
        self.pc
    }

    /// Sets the program counter.
    pub fn set_pc(&mut self, v: u32) {
        self.pc = v;
    }

    /// Status register.
    pub fn sr(&self) -> u16 {
        self.sr
    }

    /// Sets the status register (the active stack follows the S bit).
    pub fn set_sr(&mut self, v: u16) {
        self.sr = v & 0xA71F;
    }

    /// User stack pointer.
    pub fn usp(&self) -> u32 {
        self.usp
    }

    /// Supervisor stack pointer.
    pub fn ssp(&self) -> u32 {
        self.ssp
    }

    /// Sets the user stack pointer.
    pub fn set_usp(&mut self, v: u32) {
        self.usp = v;
    }

    /// Sets the supervisor stack pointer.
    pub fn set_ssp(&mut self, v: u32) {
        self.ssp = v;
    }

    /// Whether the CPU is waiting in STOP.
    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// Whether the CPU halted after a double fault.
    pub fn is_halted(&self) -> bool {
        self.halted
    }

    /// Reads an address register; register 7 is the active stack pointer.
    pub(crate) fn ar(&self, n: usize) -> u32 {
        if n < 7 {
            self.a[n]
        } else if self.sr & S_BIT != 0 {
            self.ssp
        } else {
            self.usp
        }
    }

    /// Writes an address register.
    pub(crate) fn set_ar(&mut self, n: usize, v: u32) {
        if n < 7 {
            self.a[n] = v;
        } else if self.sr & S_BIT != 0 {
            self.ssp = v;
        } else {
            self.usp = v;
        }
    }

    /// Executes one instruction (or interrupt entry) and returns the cycles used.
    pub fn step(&mut self, bus: &mut dyn M68kBus) -> u32 {
        self.cyc = 0;
        if self.halted {
            return 4;
        }
        let level = bus.interrupt_level();
        if level == 7 || u16::from(level) > (self.sr >> 8) & 7 {
            bus.acknowledge_interrupt(level);
            self.stopped = false;
            self.fault = None;
            self.interrupt(bus, level);
            return self.cyc;
        }
        if self.stopped {
            return 4;
        }
        self.fault = None;
        self.pending = None;
        self.pc_start = self.pc;
        let trace = self.sr & T_BIT != 0;
        let (saved_d, saved_ccr) = (self.d, self.sr & 0x1F);
        let op = self.fetch16(bus);
        self.ir = op;
        if self.fault.is_none() {
            self.execute(bus, op);
        }
        if self.fault.is_none() && self.pending.is_none() && self.pc & 1 != 0 {
            let pc = self.pc;
            self.fault = Some(Fault {
                addr: pc,
                read: true,
                program: true,
                pc: pc.wrapping_sub(4),
                cyc: 6,
            });
        }
        if let Some(f) = self.fault {
            if f.read {
                self.d = saved_d;
                self.sr = (self.sr & !0x1F) | saved_ccr;
            }
            if let Some((r, old, kind)) = self.side {
                match kind {
                    0 if !f.read => self.set_ar(r, old),
                    2 if !f.read => {
                        self.set_ar(r, old.wrapping_sub(2));
                    }
                    _ => {}
                }
            }
        }
        if self.fault.is_some() {
            self.address_error(bus);
        } else if let Some(p) = self.pending.take() {
            self.take_exception(bus, p.vec, p.pc, p.idle);
        } else if trace {
            let pc = self.pc;
            self.take_exception(bus, 9, pc, 14);
        }
        self.cyc
    }
}
