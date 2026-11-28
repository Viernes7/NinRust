//! Thumb instruction set (the 19 GBATEK formats).

mod alu;
mod block;
mod branch;
mod mem;

#[cfg(test)]
mod tests_alu;
#[cfg(test)]
mod tests_branch;
#[cfg(test)]
mod tests_mem;

use super::{Cpu, CpuBus, StepResult};

impl Cpu {
    /// Execute one Thumb instruction (r15 reads as the instruction address + 4).
    pub(crate) fn execute_thumb<B: CpuBus>(&mut self, bus: &mut B, op: u16) -> StepResult {
        let op = u32::from(op);
        match op >> 13 {
            0 => {
                if (op >> 11) & 3 == 3 {
                    self.t_add_sub(op);
                } else {
                    self.t_shift_imm(op);
                }
            }
            1 => self.t_imm8(op),
            2 => match (op >> 10) & 7 {
                0 => self.t_alu(bus, op),
                1 => self.t_hi_reg(op),
                2 | 3 => self.t_pc_load(bus, op),
                _ => self.t_ldst_reg(bus, op),
            },
            3 => self.t_ldst_imm(bus, op),
            4 => {
                if op & 0x1000 == 0 {
                    self.t_ldst_half(bus, op);
                } else {
                    self.t_ldst_sp(bus, op);
                }
            }
            5 => {
                if op & 0x1000 == 0 {
                    self.t_load_addr(op);
                } else {
                    match (op >> 8) & 0xF {
                        0 => self.t_add_sp(op),
                        4 | 5 => self.t_push(bus, op),
                        12 | 13 => self.t_pop(bus, op),
                        _ => return self.undefined(),
                    }
                }
            }
            6 => {
                if op & 0x1000 == 0 {
                    self.t_block(bus, op);
                } else {
                    return self.t_cond_branch(op);
                }
            }
            _ => match (op >> 11) & 3 {
                0 => self.t_branch(op),
                1 => return self.undefined(),
                _ => self.t_long_branch(op),
            },
        }
        StepResult::Normal
    }
}
