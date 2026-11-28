//! MUL, MLA, UMULL, UMLAL, SMULL, SMLAL.

use super::super::psr::{FLAG_N, FLAG_Z};
use super::super::{Cpu, CpuBus};

/// Multiplier early-termination cycles (1..=4) for operand `rs`.
fn internal_cycles(rs: u32, signed: bool) -> u32 {
    let ext = if signed && rs >> 31 != 0 { !rs } else { rs };
    match ext {
        0..=0xFF => 1,
        0x100..=0xFFFF => 2,
        0x1_0000..=0xFF_FFFF => 3,
        _ => 4,
    }
}

impl Cpu {
    pub(super) fn arm_mul<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let rd = ((op >> 16) & 0xF) as usize;
        let rn = ((op >> 12) & 0xF) as usize;
        let rs = self.regs[((op >> 8) & 0xF) as usize];
        let rm = self.regs[(op & 0xF) as usize];
        let acc = op & (1 << 21) != 0;
        let mut r = rm.wrapping_mul(rs);
        if acc {
            r = r.wrapping_add(self.regs[rn]);
        }
        bus.idle(internal_cycles(rs, true) + u32::from(acc));
        if op & (1 << 20) != 0 {
            self.set_nz(r);
        }
        self.regs[rd] = r;
    }

    pub(super) fn arm_mul_long<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let hi = ((op >> 16) & 0xF) as usize;
        let lo = ((op >> 12) & 0xF) as usize;
        let rs = self.regs[((op >> 8) & 0xF) as usize];
        let rm = self.regs[(op & 0xF) as usize];
        let signed = op & (1 << 22) != 0;
        let acc = op & (1 << 21) != 0;
        let mut r = if signed {
            (i64::from(rm as i32) * i64::from(rs as i32)) as u64
        } else {
            u64::from(rm) * u64::from(rs)
        };
        if acc {
            let a = (u64::from(self.regs[hi]) << 32) | u64::from(self.regs[lo]);
            r = r.wrapping_add(a);
        }
        bus.idle(internal_cycles(rs, signed) + 1 + u32::from(acc));
        if op & (1 << 20) != 0 {
            self.cpsr = (self.cpsr & !(FLAG_N | FLAG_Z))
                | (((r >> 63) as u32) << 31)
                | if r == 0 { FLAG_Z } else { 0 };
        }
        self.regs[lo] = r as u32;
        self.regs[hi] = (r >> 32) as u32;
    }
}
