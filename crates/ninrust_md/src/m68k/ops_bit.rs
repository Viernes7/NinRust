//! Bit manipulation instructions and TAS.

use super::ea::Ea;
use super::sr::{Sz, Z};
use super::{Bus, M68k};

impl M68k {
    /// BTST/BCHG/BCLR/BSET with a register (`dynamic`) or immediate bit number.
    pub(crate) fn op_bit(&mut self, b: Bus, op: u16, dynamic: bool) {
        let kind = (op >> 6) & 3;
        let (mode, r) = ((op >> 3) & 7, op & 7);
        let num = if dynamic {
            self.d[usize::from((op >> 9) & 7)]
        } else {
            u32::from(self.fetch16(b) & 0xFF)
        };
        let sz = if mode == 0 { Sz::L } else { Sz::B };
        let bit = num & (sz.bits() - 1);
        let e = self.ea(b, mode, r, sz);
        let v = self.read_ea(b, e, sz);
        let mask = 1u32 << bit;
        self.setf(Z, v & mask == 0);
        let nv = match kind {
            0 => v,
            1 => v ^ mask,
            2 => v & !mask,
            _ => v | mask,
        };
        if kind != 0 {
            self.write_ea(b, e, sz, nv);
        }
        if matches!(e, Ea::Dn(_)) {
            self.cyc += [2, 4, 6, 4][usize::from(kind)];
        }
    }

    /// TAS: sets the flags and bit 7; the memory write-back is not performed (Mega Drive bus).
    pub(crate) fn op_tas(&mut self, b: Bus, op: u16) {
        let e = self.ea(b, (op >> 3) & 7, op & 7, Sz::B);
        let v = self.read_ea(b, e, Sz::B);
        self.logic_flags(v, Sz::B);
        if let Ea::Dn(_) = e {
            self.write_ea(b, e, Sz::B, v | 0x80);
        } else {
            self.cyc += 6;
        }
    }
}
