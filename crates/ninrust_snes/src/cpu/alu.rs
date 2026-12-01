//! Arithmetic, logic, compare and shift helpers.

use super::regs::{Cpu, FLAG_C, FLAG_D, FLAG_N, FLAG_V, FLAG_Z};

/// Read-modify-write operations.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Rmw {
    Asl,
    Rol,
    Lsr,
    Ror,
    Inc,
    Dec,
    Tsb,
    Trb,
}

impl Cpu {
    fn width(wide: bool) -> (u32, u32) {
        if wide { (16, 0xFFFF) } else { (8, 0xFF) }
    }

    /// ADC / SBC core. For SBC the caller passes the one's complement of the operand
    /// and `sub = true` so the decimal correction runs in the subtract direction.
    fn add_core(&mut self, v: u16, wide: bool, sub: bool) {
        let (n, mask) = Self::width(wide);
        let a = i64::from(self.r.a) & i64::from(mask);
        let v = i64::from(v) & i64::from(mask);
        let carry = i64::from(self.r.p & FLAG_C);
        let sign = i64::from(mask & !(mask >> 1));
        let decimal = self.flag(FLAG_D);
        let mut res;
        if decimal {
            res = 0i64;
            let mut c = carry;
            let top = n - 4;
            for i in (0..top).step_by(4) {
                let mut s = ((a >> i) & 0xF) + ((v >> i) & 0xF) + c;
                if sub {
                    if s <= 0xF {
                        s -= 6;
                    }
                } else if s > 9 {
                    s += 6;
                }
                c = i64::from(s > 0xF);
                res |= (s & 0xF) << i;
            }
            let s = ((a >> top) & 0xF) + ((v >> top) & 0xF) + c;
            res |= s << top;
        } else {
            res = a + v + carry;
        }
        let overflow = !(a ^ v) & (a ^ res) & sign != 0;
        if decimal {
            let hi = 6i64 << (n - 4);
            if sub {
                if res <= i64::from(mask) {
                    res -= hi;
                }
            } else if res > ((0x9F_i64 << (n - 8)) | ((1 << (n - 8)) - 1)) {
                res += hi;
            }
        }
        self.set_flag(FLAG_V, overflow);
        self.set_flag(FLAG_C, res > i64::from(mask));
        let r = (res & i64::from(mask)) as u16;
        self.set_a(r, wide);
        self.set_nz(r, wide);
    }

    pub(super) fn do_adc(&mut self, v: u16, wide: bool) {
        self.add_core(v, wide, false);
    }

    pub(super) fn do_sbc(&mut self, v: u16, wide: bool) {
        self.add_core(!v, wide, true);
    }

    /// CMP/CPX/CPY: carry when `reg >= v`, N/Z from the difference.
    pub(super) fn do_cmp(&mut self, reg: u16, v: u16, wide: bool) {
        let (_, mask) = Self::width(wide);
        let (r, v) = (u32::from(reg) & mask, u32::from(v) & mask);
        self.set_flag(FLAG_C, r >= v);
        self.set_nz(r.wrapping_sub(v) as u16, wide);
    }

    /// BIT: Z from A & v; N and V from the operand unless immediate.
    pub(super) fn do_bit(&mut self, v: u16, wide: bool, imm: bool) {
        let (_, mask) = Self::width(wide);
        let z = u32::from(self.r.a & v) & mask == 0;
        self.set_flag(FLAG_Z, z);
        if !imm {
            let top = if wide { 0x8000 } else { 0x80 };
            let next = top >> 1;
            self.set_flag(FLAG_N, v & top != 0);
            self.set_flag(FLAG_V, v & next != 0);
        }
    }

    /// Computes a read-modify-write result, updating the flags.
    pub(super) fn rmw_value(&mut self, op: Rmw, v: u16, wide: bool) -> u16 {
        let (_, mask) = Self::width(wide);
        let v = u32::from(v) & mask;
        let top = (mask + 1) >> 1;
        let carry = u32::from(self.r.p & FLAG_C);
        let r = match op {
            Rmw::Asl => {
                self.set_flag(FLAG_C, v & top != 0);
                v << 1
            }
            Rmw::Rol => {
                self.set_flag(FLAG_C, v & top != 0);
                (v << 1) | carry
            }
            Rmw::Lsr => {
                self.set_flag(FLAG_C, v & 1 != 0);
                v >> 1
            }
            Rmw::Ror => {
                self.set_flag(FLAG_C, v & 1 != 0);
                (v >> 1) | (carry * top)
            }
            Rmw::Inc => v.wrapping_add(1),
            Rmw::Dec => v.wrapping_sub(1),
            Rmw::Tsb | Rmw::Trb => {
                let a = u32::from(self.r.a) & mask;
                self.set_flag(FLAG_Z, a & v == 0);
                return if op == Rmw::Tsb {
                    (v | a) as u16
                } else {
                    (v & !a) as u16
                };
            }
        };
        let r = (r & mask) as u16;
        self.set_nz(r, wide);
        r
    }
}
