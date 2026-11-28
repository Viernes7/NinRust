//! Data processing instructions.

use super::super::shifter::{shift_imm, shift_reg};
use super::super::{Cpu, CpuBus};

/// `a + b + carry` returning (result, carry out, signed overflow).
fn add_c(a: u32, b: u32, c: bool) -> (u32, bool, bool) {
    let sum = u64::from(a) + u64::from(b) + u64::from(c);
    let r = sum as u32;
    (r, sum >> 32 != 0, (!(a ^ b) & (a ^ r)) >> 31 != 0)
}

impl Cpu {
    pub(super) fn arm_data_proc<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let opc = (op >> 21) & 0xF;
        let s = op & (1 << 20) != 0;
        let rn = ((op >> 16) & 0xF) as usize;
        let rd = ((op >> 12) & 0xF) as usize;
        let c = self.flag_c();
        let mut a = self.regs[rn];
        let (b, shc) = if op & (1 << 25) != 0 {
            let rot = ((op >> 8) & 0xF) * 2;
            let v = (op & 0xFF).rotate_right(rot);
            (v, if rot == 0 { c } else { v >> 31 != 0 })
        } else {
            let rm = (op & 0xF) as usize;
            let kind = (op >> 5) & 3;
            let mut v = self.regs[rm];
            if op & 0x10 != 0 {
                let amt = self.regs[((op >> 8) & 0xF) as usize] & 0xFF;
                bus.idle(1);
                if rm == 15 {
                    v = v.wrapping_add(4);
                }
                if rn == 15 {
                    a = a.wrapping_add(4);
                }
                shift_reg(kind, v, amt, c)
            } else {
                shift_imm(kind, v, (op >> 7) & 0x1F, c)
            }
        };
        let (res, carry, ovf) = match opc {
            0 | 8 => (a & b, shc, None),
            1 | 9 => (a ^ b, shc, None),
            12 => (a | b, shc, None),
            13 => (b, shc, None),
            14 => (a & !b, shc, None),
            15 => (!b, shc, None),
            2 | 10 => arith(add_c(a, !b, true)),
            3 => arith(add_c(b, !a, true)),
            4 | 11 => arith(add_c(a, b, false)),
            5 => arith(add_c(a, b, c)),
            6 => arith(add_c(a, !b, c)),
            _ => arith(add_c(b, !a, c)),
        };
        let test = (8..=11).contains(&opc);
        if s {
            if rd == 15 {
                self.restore_spsr();
            } else {
                self.set_nz(res);
                self.set_c(carry);
                if let Some(v) = ovf {
                    self.set_v(v);
                }
            }
        }
        if !test {
            if rd == 15 {
                self.write_pc(res);
            } else {
                self.regs[rd] = res;
            }
        }
    }
}

fn arith(r: (u32, bool, bool)) -> (u32, bool, Option<bool>) {
    (r.0, r.1, Some(r.2))
}
