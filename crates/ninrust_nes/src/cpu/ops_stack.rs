//! Stack operations, JSR, RTS, RTI and BRK.

use super::bus::CpuBus;
use super::decode::Op;
use super::{Cpu, FLAG_B, FLAG_U};

impl Cpu {
    /// Executes a stack-related instruction (opcode already fetched).
    pub(super) fn exec_stack<B: CpuBus>(&mut self, bus: &mut B, op: Op) {
        match op {
            Op::Pha => {
                self.rd(bus, self.regs.pc);
                self.push(bus, self.regs.a);
            }
            Op::Php => {
                self.rd(bus, self.regs.pc);
                self.push(bus, self.regs.p | FLAG_B | FLAG_U);
            }
            Op::Pla => {
                self.rd(bus, self.regs.pc);
                self.rd(bus, 0x0100 | u16::from(self.regs.sp));
                let v = self.pull(bus);
                self.regs.a = v;
                self.set_nz(v);
            }
            Op::Plp => {
                self.rd(bus, self.regs.pc);
                self.rd(bus, 0x0100 | u16::from(self.regs.sp));
                let v = self.pull(bus);
                self.regs.p = (v & !FLAG_B) | FLAG_U;
            }
            Op::Jsr => {
                let lo = self.fetch(bus);
                self.rd(bus, 0x0100 | u16::from(self.regs.sp));
                let pc = self.regs.pc;
                self.push(bus, (pc >> 8) as u8);
                self.push(bus, pc as u8);
                let hi = self.rd(bus, self.regs.pc);
                self.regs.pc = u16::from(hi) << 8 | u16::from(lo);
            }
            Op::Rts => {
                self.rd(bus, self.regs.pc);
                self.rd(bus, 0x0100 | u16::from(self.regs.sp));
                let lo = self.pull(bus);
                let hi = self.pull(bus);
                let pc = u16::from(hi) << 8 | u16::from(lo);
                self.rd(bus, pc);
                self.regs.pc = pc.wrapping_add(1);
            }
            Op::Rti => {
                self.rd(bus, self.regs.pc);
                self.rd(bus, 0x0100 | u16::from(self.regs.sp));
                let p = self.pull(bus);
                let lo = self.pull(bus);
                let hi = self.pull(bus);
                self.regs.p = (p & !FLAG_B) | FLAG_U;
                self.regs.pc = u16::from(hi) << 8 | u16::from(lo);
            }
            _ => self.interrupt_sequence(bus, None),
        }
    }
}
