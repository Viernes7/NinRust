//! Status register helpers, operand sizes and condition codes.

use super::M68k;

/// Carry flag.
pub(crate) const C: u16 = 1;
/// Overflow flag.
pub(crate) const V: u16 = 2;
/// Zero flag.
pub(crate) const Z: u16 = 4;
/// Negative flag.
pub(crate) const N: u16 = 8;
/// Extend flag.
pub(crate) const X: u16 = 16;
/// Supervisor bit.
pub(crate) const S_BIT: u16 = 0x2000;
/// Trace bit.
pub(crate) const T_BIT: u16 = 0x8000;

/// Operand size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sz {
    B,
    W,
    L,
}

impl Sz {
    /// Decodes the 2-bit size field (0 = byte, 1 = word, 2 = long).
    pub(crate) fn from_bits(bits: u16) -> Option<Sz> {
        match bits & 3 {
            0 => Some(Sz::B),
            1 => Some(Sz::W),
            2 => Some(Sz::L),
            _ => None,
        }
    }

    /// Value mask.
    pub(crate) fn mask(self) -> u32 {
        match self {
            Sz::B => 0xFF,
            Sz::W => 0xFFFF,
            Sz::L => 0xFFFF_FFFF,
        }
    }

    /// Sign bit.
    pub(crate) fn msb(self) -> u32 {
        match self {
            Sz::B => 0x80,
            Sz::W => 0x8000,
            Sz::L => 0x8000_0000,
        }
    }

    /// Size in bytes.
    pub(crate) fn bytes(self) -> u32 {
        match self {
            Sz::B => 1,
            Sz::W => 2,
            Sz::L => 4,
        }
    }

    /// Number of bits.
    pub(crate) fn bits(self) -> u32 {
        self.bytes() * 8
    }

    /// Sign-extends a value of this size to 32 bits.
    pub(crate) fn sext(self, v: u32) -> u32 {
        match self {
            Sz::B => v as u8 as i8 as i32 as u32,
            Sz::W => v as u16 as i16 as i32 as u32,
            Sz::L => v,
        }
    }
}

impl M68k {
    /// Returns whether a flag is set.
    pub(crate) fn flag(&self, f: u16) -> bool {
        self.sr & f != 0
    }

    /// Sets or clears a flag.
    pub(crate) fn setf(&mut self, f: u16, on: bool) {
        if on {
            self.sr |= f;
        } else {
            self.sr &= !f;
        }
    }

    /// Sets N and Z from a result of the given size.
    pub(crate) fn nz(&mut self, r: u32, sz: Sz) {
        self.setf(N, r & sz.msb() != 0);
        self.setf(Z, r & sz.mask() == 0);
    }

    /// Sets N and Z and clears V and C (logic and move instructions).
    pub(crate) fn logic_flags(&mut self, r: u32, sz: Sz) {
        self.nz(r, sz);
        self.sr &= !(V | C);
    }

    /// Evaluates a 4-bit condition code.
    pub(crate) fn cond(&self, cc: u16) -> bool {
        let (c, v, z, n) = (self.flag(C), self.flag(V), self.flag(Z), self.flag(N));
        match cc & 15 {
            0 => true,
            1 => false,
            2 => !c && !z,
            3 => c || z,
            4 => !c,
            5 => c,
            6 => !z,
            7 => z,
            8 => !v,
            9 => v,
            10 => !n,
            11 => n,
            12 => n == v,
            13 => n != v,
            14 => !z && n == v,
            _ => z || n != v,
        }
    }
}
