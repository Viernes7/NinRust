//! ARM instruction decoding and dispatch.

use super::super::psr::condition_passed;
use super::super::{Cpu, CpuBus, Exception, StepResult};

impl Cpu {
    pub(crate) fn undefined(&mut self) -> StepResult {
        self.enter_exception(Exception::Undefined);
        StepResult::Normal
    }

    /// Execute one ARM instruction (the condition is checked here).
    pub(crate) fn execute_arm<B: CpuBus>(&mut self, bus: &mut B, op: u32) -> StepResult {
        if !condition_passed(self.cpsr, op >> 28) {
            return StepResult::Normal;
        }
        match (op >> 25) & 7 {
            0 => {
                if op & 0x0FFF_FFF0 == 0x012F_FF10 {
                    self.arm_bx(op);
                } else if op & 0xF0 == 0x90 {
                    if op & 0x0FC0_00F0 == 0x0000_0090 {
                        self.arm_mul(bus, op);
                    } else if op & 0x0F80_00F0 == 0x0080_0090 {
                        self.arm_mul_long(bus, op);
                    } else if op & 0x0FB0_0FF0 == 0x0100_0090 {
                        self.arm_swap(bus, op);
                    } else {
                        return self.undefined();
                    }
                } else if op & 0x90 == 0x90 {
                    return self.arm_halfword(bus, op);
                } else if op & 0x0190_0000 == 0x0100_0000 {
                    return self.arm_psr(op);
                } else {
                    self.arm_data_proc(bus, op);
                }
            }
            1 => {
                if op & 0x0190_0000 == 0x0100_0000 {
                    return self.arm_psr(op);
                }
                self.arm_data_proc(bus, op);
            }
            2 => self.arm_single_transfer(bus, op),
            3 => {
                if op & 0x10 != 0 {
                    return self.undefined();
                }
                self.arm_single_transfer(bus, op);
            }
            4 => self.arm_block(bus, op),
            5 => self.arm_branch(op),
            6 => return self.undefined(),
            _ => {
                if op & (1 << 24) == 0 {
                    return self.undefined();
                }
                if self.hle_swi {
                    return StepResult::Swi(((op >> 16) & 0xFF) as u8);
                }
                self.enter_exception(Exception::Swi);
            }
        }
        StepResult::Normal
    }
}
