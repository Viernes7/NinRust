//! Formats 16-19: conditional branch, SWI, branch and long branch with link.

use super::super::psr::condition_passed;
use super::super::{Cpu, Exception, StepResult};

impl Cpu {
    /// Format 16 (conditional branch) and format 17 (SWI).
    pub(super) fn t_cond_branch(&mut self, op: u32) -> StepResult {
        let cond = (op >> 8) & 0xF;
        match cond {
            0xE => return self.undefined(),
            0xF => {
                if self.hle_swi {
                    return StepResult::Swi((op & 0xFF) as u8);
                }
                self.enter_exception(Exception::Swi);
            }
            _ => {
                if condition_passed(self.cpsr, cond) {
                    let off = i32::from(op as u8 as i8) * 2;
                    self.write_pc(self.regs[15].wrapping_add(off as u32));
                }
            }
        }
        StepResult::Normal
    }

    /// Format 18: unconditional branch.
    pub(super) fn t_branch(&mut self, op: u32) {
        let off = (((op << 21) as i32) >> 20) as u32;
        self.write_pc(self.regs[15].wrapping_add(off));
    }

    /// Format 19: the two halves of BL.
    pub(super) fn t_long_branch(&mut self, op: u32) {
        let off = op & 0x7FF;
        if op & 0x800 == 0 {
            let hi = (((off << 21) as i32) >> 9) as u32;
            self.regs[14] = self.regs[15].wrapping_add(hi);
        } else {
            let target = self.regs[14].wrapping_add(off << 1);
            self.regs[14] = self.regs[15].wrapping_sub(2) | 1;
            self.write_pc(target);
        }
    }
}
