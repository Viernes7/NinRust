//! Branches, jumps, implied operations and KIL.

use super::bus::{CpuBus, InterruptLines};
use super::decode::Op;
use super::{Cpu, FLAG_C, FLAG_D, FLAG_I, FLAG_N, FLAG_V, FLAG_Z};

impl Cpu {
    /// Conditional branch. Returns the interrupt lines captured after the
    /// operand fetch when the branch is taken without a page cross.
    pub(super) fn branch<B: CpuBus>(&mut self, bus: &mut B, opcode: u8) -> Option<InterruptLines> {
        let flag = [FLAG_N, FLAG_V, FLAG_C, FLAG_Z][usize::from(opcode >> 6)];
        let expected = opcode & 0x20 != 0;
        let offset = self.fetch(bus);
        let early = bus.interrupts();
        if (self.regs.p & flag != 0) != expected {
            return None;
        }
        self.rd(bus, self.regs.pc);
        let old = self.regs.pc;
        let new = old.wrapping_add(offset as i8 as u16);
        if old & 0xFF00 != new & 0xFF00 {
            self.rd(bus, old & 0xFF00 | new & 0x00FF);
            self.regs.pc = new;
            return None;
        }
        self.regs.pc = new;
        Some(early)
    }

    /// JMP, JMP (indirect) and KIL.
    pub(super) fn exec_jump<B: CpuBus>(&mut self, bus: &mut B, op: Op) {
        match op {
            Op::Jmp => {
                let lo = self.fetch(bus);
                let hi = self.rd(bus, self.regs.pc);
                self.regs.pc = u16::from(hi) << 8 | u16::from(lo);
            }
            Op::JmpInd => {
                let lo = self.fetch(bus);
                let hi = self.fetch(bus);
                let ptr = u16::from(hi) << 8 | u16::from(lo);
                let l = self.rd(bus, ptr);
                let h = self.rd(bus, ptr & 0xFF00 | (ptr.wrapping_add(1) & 0x00FF));
                self.regs.pc = u16::from(h) << 8 | u16::from(l);
            }
            _ => self.jammed = true,
        }
    }

    /// Two-cycle implied operations.
    pub(super) fn exec_implied<B: CpuBus>(&mut self, bus: &mut B, op: Op) {
        self.rd(bus, self.regs.pc);
        let r = self.regs;
        match op {
            Op::Tax => self.load_x(r.a),
            Op::Tay => self.load_y(r.a),
            Op::Txa => self.load_a(r.x),
            Op::Tya => self.load_a(r.y),
            Op::Tsx => self.load_x(r.sp),
            Op::Txs => self.regs.sp = r.x,
            Op::Inx => self.load_x(r.x.wrapping_add(1)),
            Op::Iny => self.load_y(r.y.wrapping_add(1)),
            Op::Dex => self.load_x(r.x.wrapping_sub(1)),
            Op::Dey => self.load_y(r.y.wrapping_sub(1)),
            Op::Clc => self.set_flag(FLAG_C, false),
            Op::Sec => self.set_flag(FLAG_C, true),
            Op::Cli => self.set_flag(FLAG_I, false),
            Op::Sei => self.set_flag(FLAG_I, true),
            Op::Clv => self.set_flag(FLAG_V, false),
            Op::Cld => self.set_flag(FLAG_D, false),
            Op::Sed => self.set_flag(FLAG_D, true),
            _ => {}
        }
    }

    fn load_a(&mut self, v: u8) {
        self.regs.a = v;
        self.set_nz(v);
    }

    fn load_x(&mut self, v: u8) {
        self.regs.x = v;
        self.set_nz(v);
    }

    fn load_y(&mut self, v: u8) {
        self.regs.y = v;
        self.set_nz(v);
    }
}
