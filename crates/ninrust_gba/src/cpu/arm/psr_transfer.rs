//! MRS / MSR.

use super::super::psr::{FLAG_T, bank_index};
use super::super::{Cpu, StepResult};

impl Cpu {
    pub(super) fn arm_psr(&mut self, op: u32) -> StepResult {
        let use_spsr = op & (1 << 22) != 0;
        let imm = op & (1 << 25) != 0;
        if op & 0x0FBF_0FFF == 0x010F_0000 {
            let rd = ((op >> 12) & 0xF) as usize;
            self.regs[rd] = if use_spsr { self.spsr() } else { self.cpsr };
            return StepResult::Normal;
        }
        let valid = if imm {
            op & 0x0FB0_F000 == 0x0320_F000
        } else {
            op & 0x0FB0_FFF0 == 0x0120_F000
        };
        if !valid {
            return self.undefined();
        }
        let value = if imm {
            (op & 0xFF).rotate_right(((op >> 8) & 0xF) * 2)
        } else {
            self.regs[(op & 0xF) as usize]
        };
        let mut mask = 0u32;
        for i in 0..4 {
            if op & (1 << (16 + i)) != 0 {
                mask |= 0xFF << (8 * i);
            }
        }
        if use_spsr {
            if bank_index(self.cpsr) != 0 {
                let old = self.spsr();
                self.set_spsr((old & !mask) | (value & mask));
            }
        } else {
            if self.cpsr & 0x1F == 0x10 {
                mask &= 0xFF00_0000;
            }
            mask &= !FLAG_T;
            let new = (self.cpsr & !mask) | (value & mask);
            self.set_cpsr(new);
        }
        StepResult::Normal
    }
}
