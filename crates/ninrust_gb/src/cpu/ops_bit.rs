//! Rotates, shifts and bit tests.

use super::Cpu;
use super::registers::{FLAG_C, FLAG_H, FLAG_N, FLAG_Z};

impl Cpu {
    /// Rotate/shift `kind` (RLC RRC RL RR SLA SRA SWAP SRL) on `v`; sets Z/N/H/C.
    pub(super) fn rot(&mut self, kind: u8, v: u8) -> u8 {
        let c_in = u8::from(self.regs.flag(FLAG_C));
        let (r, c) = match kind & 7 {
            0 => (v.rotate_left(1), v >> 7),
            1 => (v.rotate_right(1), v & 1),
            2 => ((v << 1) | c_in, v >> 7),
            3 => ((v >> 1) | (c_in << 7), v & 1),
            4 => (v << 1, v >> 7),
            5 => ((v >> 1) | (v & 0x80), v & 1),
            6 => (v.rotate_left(4), 0),
            _ => (v >> 1, v & 1),
        };
        self.regs.set_flags(r == 0, false, false, c != 0);
        r
    }

    /// BIT `y`,`v`: Z from the tested bit, N=0, H=1, C unaffected.
    pub(super) fn bit(&mut self, y: u8, v: u8) {
        self.regs.set_flag(FLAG_Z, v & (1 << y) == 0);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, true);
    }
}
