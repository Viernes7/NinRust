//! 6502 CPU core (Ricoh 2A03, no decimal mode).
//!
//! Every cycle is exactly one bus access, dummy reads and dummy writes
//! included, so the bus can advance the rest of the machine per access.

pub mod bus;

mod addressing;
mod decode;
mod interrupts;
mod ops_alu;
mod ops_flow;
mod ops_stack;
mod ops_unofficial;
mod registers;
mod state;

#[cfg(test)]
mod test_bus;
#[cfg(test)]
mod tests_addressing;
#[cfg(test)]
mod tests_alu;
#[cfg(test)]
mod tests_interrupts;
#[cfg(test)]
mod tests_misc;

pub use registers::{FLAG_B, FLAG_C, FLAG_D, FLAG_I, FLAG_N, FLAG_U, FLAG_V, FLAG_Z, Registers};

use bus::{CpuBus, InterruptLines};
use decode::{Access, Op, decode};

/// Interrupt latched by the previous instruction's polling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pending {
    Nmi,
    Irq,
}

/// The 2A03 CPU.
#[derive(Debug, Clone)]
pub struct Cpu {
    regs: Registers,
    cycles: u64,
    jammed: bool,
    pending: Option<Pending>,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    /// Creates a CPU in its power-on register state; call [`Cpu::reset`]
    /// right after.
    pub fn new() -> Self {
        Self {
            regs: Registers {
                a: 0,
                x: 0,
                y: 0,
                sp: 0,
                pc: 0,
                p: FLAG_I | FLAG_U,
            },
            cycles: 0,
            jammed: false,
            pending: None,
        }
    }

    /// Registers (read only).
    pub fn registers(&self) -> &Registers {
        &self.regs
    }

    /// Registers (mutable).
    pub fn registers_mut(&mut self) -> &mut Registers {
        &mut self.regs
    }

    /// Number of bus accesses (CPU cycles) made so far.
    pub fn cycles(&self) -> u64 {
        self.cycles
    }

    /// Overrides the cycle counter (test harnesses).
    pub fn set_cycles(&mut self, c: u64) {
        self.cycles = c;
    }

    /// True once a KIL/JAM opcode has been executed.
    pub fn is_jammed(&self) -> bool {
        self.jammed
    }

    /// Runs the 7-cycle reset sequence (no stack writes).
    pub fn reset<B: CpuBus>(&mut self, bus: &mut B) {
        self.jammed = false;
        self.pending = None;
        self.rd(bus, self.regs.pc);
        self.rd(bus, self.regs.pc);
        for _ in 0..3 {
            self.rd(bus, 0x0100 | u16::from(self.regs.sp));
            self.regs.sp = self.regs.sp.wrapping_sub(1);
        }
        self.regs.p |= FLAG_I;
        self.regs.pc = self.read_vector(bus, 0xFFFC);
    }

    /// Runs one whole instruction, or the interrupt sequence latched by the
    /// previous instruction.
    pub fn step<B: CpuBus>(&mut self, bus: &mut B) {
        if self.jammed {
            self.rd(bus, self.regs.pc);
            return;
        }
        if let Some(kind) = self.pending.take() {
            self.interrupt_sequence(bus, Some(kind));
            return;
        }
        let i_before = self.regs.p & FLAG_I != 0;
        let opcode = self.fetch(bus);
        let (op, mode) = decode(opcode);
        let early = self.execute(bus, opcode, op, mode);
        if self.jammed {
            return;
        }
        if op == Op::Brk {
            // Like the hardware interrupt entry, BRK does not poll at its end:
            // the first handler instruction always runs before a pending NMI.
            return;
        }
        let lines = early.unwrap_or_else(|| bus.interrupts());
        let i_flag = if matches!(op, Op::Cli | Op::Sei | Op::Plp) {
            i_before
        } else {
            self.regs.p & FLAG_I != 0
        };
        self.poll(lines, i_flag);
    }

    /// Latches an interrupt for the next `step`.
    fn poll(&mut self, lines: InterruptLines, i_flag: bool) {
        if lines.nmi {
            self.pending = Some(Pending::Nmi);
        } else if lines.irq && !i_flag {
            self.pending = Some(Pending::Irq);
        }
    }

    /// Executes a decoded instruction. Returns interrupt lines captured
    /// earlier than the last cycle (taken branches without page cross).
    fn execute<B: CpuBus>(
        &mut self,
        bus: &mut B,
        opcode: u8,
        op: Op,
        mode: decode::Mode,
    ) -> Option<InterruptLines> {
        match op {
            Op::Branch => return self.branch(bus, opcode),
            Op::Brk | Op::Jsr | Op::Rts | Op::Rti | Op::Pha | Op::Php | Op::Pla | Op::Plp => {
                self.exec_stack(bus, op)
            }
            Op::Jmp | Op::JmpInd | Op::Kil => self.exec_jump(bus, op),
            _ if mode == decode::Mode::Imp => self.exec_implied(bus, op),
            _ if mode == decode::Mode::Acc => {
                self.rd(bus, self.regs.pc);
                self.regs.a = self.rmw_value(op, self.regs.a);
            }
            _ => self.exec_memory(bus, op, mode),
        }
        None
    }

    /// Operations with an effective address: read, write or RMW.
    fn exec_memory<B: CpuBus>(&mut self, bus: &mut B, op: Op, mode: decode::Mode) {
        let access = op.access();
        let (addr, crossed) = self.operand_addr(bus, mode, access);
        match access {
            Access::Read => {
                let v = self.rd(bus, addr);
                self.apply_read(op, v);
            }
            Access::Write => self.exec_store(bus, op, mode, addr, crossed),
            Access::Rmw => {
                let v = self.rd(bus, addr);
                self.wr(bus, addr, v);
                let r = self.rmw_value(op, v);
                self.wr(bus, addr, r);
            }
        }
    }

    /// One bus read (one cycle).
    pub(super) fn rd<B: CpuBus>(&mut self, bus: &mut B, addr: u16) -> u8 {
        self.cycles = self.cycles.wrapping_add(1);
        bus.read(addr)
    }

    /// One bus write (one cycle).
    pub(super) fn wr<B: CpuBus>(&mut self, bus: &mut B, addr: u16, v: u8) {
        self.cycles = self.cycles.wrapping_add(1);
        bus.write(addr, v);
    }

    /// Reads the byte at PC and increments PC.
    pub(super) fn fetch<B: CpuBus>(&mut self, bus: &mut B) -> u8 {
        let v = self.rd(bus, self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(1);
        v
    }

    /// Reads a little-endian vector.
    pub(super) fn read_vector<B: CpuBus>(&mut self, bus: &mut B, addr: u16) -> u16 {
        let lo = self.rd(bus, addr);
        let hi = self.rd(bus, addr.wrapping_add(1));
        u16::from(hi) << 8 | u16::from(lo)
    }

    /// Pushes a byte on the stack.
    pub(super) fn push<B: CpuBus>(&mut self, bus: &mut B, v: u8) {
        self.wr(bus, 0x0100 | u16::from(self.regs.sp), v);
        self.regs.sp = self.regs.sp.wrapping_sub(1);
    }

    /// Pulls a byte from the stack.
    pub(super) fn pull<B: CpuBus>(&mut self, bus: &mut B) -> u8 {
        self.regs.sp = self.regs.sp.wrapping_add(1);
        self.rd(bus, 0x0100 | u16::from(self.regs.sp))
    }
}
