//! B, BL, BX.

use super::super::Cpu;
use super::super::psr::FLAG_T;

impl Cpu {
    pub(super) fn arm_branch(&mut self, op: u32) {
        let offset = (((op << 8) as i32) >> 6) as u32;
        let target = self.regs[15].wrapping_add(offset);
        if op & (1 << 24) != 0 {
            self.regs[14] = self.regs[15].wrapping_sub(4);
        }
        self.write_pc(target);
    }

    pub(super) fn arm_bx(&mut self, op: u32) {
        let v = self.regs[(op & 0xF) as usize];
        if v & 1 != 0 {
            self.cpsr |= FLAG_T;
        } else {
            self.cpsr &= !FLAG_T;
        }
        self.write_pc(v);
    }
}
