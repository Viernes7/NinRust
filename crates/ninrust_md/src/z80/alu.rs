//! Pure 8/16-bit arithmetic helpers returning `(result, flags)`.

use super::flags::*;

/// `a + v + carry`.
pub fn add8(a: u8, v: u8, c: u8) -> (u8, u8) {
    let s = u16::from(a) + u16::from(v) + u16::from(c);
    let r = s as u8;
    let mut f = sz(r) | (r & XY) | ((a ^ v ^ r) & H);
    if (!(a ^ v) & (a ^ r) & 0x80) != 0 {
        f |= P;
    }
    if s > 0xFF {
        f |= C;
    }
    (r, f)
}

/// `a - v - carry`.
pub fn sub8(a: u8, v: u8, c: u8) -> (u8, u8) {
    let s = i16::from(a) - i16::from(v) - i16::from(c);
    let r = s as u8;
    let mut f = sz(r) | (r & XY) | ((a ^ v ^ r) & H) | N;
    if ((a ^ v) & (a ^ r) & 0x80) != 0 {
        f |= P;
    }
    if s < 0 {
        f |= C;
    }
    (r, f)
}

/// `a & v`.
pub fn and8(a: u8, v: u8) -> (u8, u8) {
    let r = a & v;
    (r, szxyp(r) | H)
}

/// `a | v`.
pub fn or8(a: u8, v: u8) -> (u8, u8) {
    let r = a | v;
    (r, szxyp(r))
}

/// `a ^ v`.
pub fn xor8(a: u8, v: u8) -> (u8, u8) {
    let r = a ^ v;
    (r, szxyp(r))
}

/// `CP`: subtract flags with X/Y taken from the operand.
pub fn cp8(a: u8, v: u8) -> u8 {
    let (_, f) = sub8(a, v, 0);
    (f & !XY) | (v & XY)
}

/// `INC`, keeping the carry from `f`.
pub fn inc8(v: u8, f: u8) -> (u8, u8) {
    let r = v.wrapping_add(1);
    let mut nf = (f & C) | sz(r) | (r & XY);
    if r & 0x0F == 0 {
        nf |= H;
    }
    if v == 0x7F {
        nf |= P;
    }
    (r, nf)
}

/// `DEC`, keeping the carry from `f`.
pub fn dec8(v: u8, f: u8) -> (u8, u8) {
    let r = v.wrapping_sub(1);
    let mut nf = (f & C) | sz(r) | (r & XY) | N;
    if v & 0x0F == 0 {
        nf |= H;
    }
    if v == 0x80 {
        nf |= P;
    }
    (r, nf)
}

/// Exact `DAA`.
pub fn daa(a: u8, f: u8) -> (u8, u8) {
    let mut corr = 0u8;
    let mut carry = f & C;
    if f & H != 0 || (a & 0x0F) > 9 {
        corr |= 0x06;
    }
    if carry != 0 || a > 0x99 {
        corr |= 0x60;
        carry = C;
    }
    let sub = f & N != 0;
    let r = if sub {
        a.wrapping_sub(corr)
    } else {
        a.wrapping_add(corr)
    };
    let h = if sub {
        if f & H != 0 && (a & 0x0F) < 6 { H } else { 0 }
    } else if (a & 0x0F) > 9 {
        H
    } else {
        0
    };
    (r, szxyp(r) | (f & N) | h | carry)
}

/// CB-group rotate/shift selected by `kind` (0..=7: RLC RRC RL RR SLA SRA SLL SRL).
pub fn rot(kind: u8, v: u8, f: u8) -> (u8, u8) {
    let cin = f & C;
    let (r, c) = match kind {
        0 => (v.rotate_left(1), v >> 7),
        1 => (v.rotate_right(1), v & 1),
        2 => ((v << 1) | cin, v >> 7),
        3 => ((v >> 1) | (cin << 7), v & 1),
        4 => (v << 1, v >> 7),
        5 => ((v >> 1) | (v & 0x80), v & 1),
        6 => ((v << 1) | 1, v >> 7),
        _ => (v >> 1, v & 1),
    };
    (r, szxyp(r) | c)
}

/// `ADD HL,rr` family (keeps S, Z, P from `f`).
pub fn add16(a: u16, v: u16, f: u8) -> (u16, u8) {
    let s = u32::from(a) + u32::from(v);
    let r = s as u16;
    let nf = (f & (S | Z | P))
        | (((a ^ v ^ r) >> 8) as u8 & H)
        | ((r >> 8) as u8 & XY)
        | u8::from(s > 0xFFFF);
    (r, nf)
}

/// `ADC HL,rr`.
pub fn adc16(a: u16, v: u16, c: u8) -> (u16, u8) {
    let s = u32::from(a) + u32::from(v) + u32::from(c);
    let r = s as u16;
    let mut f = ((r >> 8) as u8 & (S | XY)) | (((a ^ v ^ r) >> 8) as u8 & H);
    if r == 0 {
        f |= Z;
    }
    if (!(a ^ v) & (a ^ r) & 0x8000) != 0 {
        f |= P;
    }
    if s > 0xFFFF {
        f |= C;
    }
    (r, f)
}

/// `SBC HL,rr`.
pub fn sbc16(a: u16, v: u16, c: u8) -> (u16, u8) {
    let s = i32::from(a) - i32::from(v) - i32::from(c);
    let r = s as u16;
    let mut f = ((r >> 8) as u8 & (S | XY)) | (((a ^ v ^ r) >> 8) as u8 & H) | N;
    if r == 0 {
        f |= Z;
    }
    if ((a ^ v) & (a ^ r) & 0x8000) != 0 {
        f |= P;
    }
    if s < 0 {
        f |= C;
    }
    (r, f)
}
