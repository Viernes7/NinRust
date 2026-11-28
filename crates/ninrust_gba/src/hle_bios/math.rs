//! Div, Sqrt, ArcTan, ArcTan2.

/// Returns (quotient, remainder, |quotient|). Division by zero follows mGBA.
pub fn div(num: i32, den: i32) -> (i32, i32, u32) {
    if den == 0 {
        let q = if num < 0 { -1 } else { 1 };
        return (q, num, 1);
    }
    let q = num.wrapping_div(den);
    (q, num.wrapping_rem(den), q.unsigned_abs())
}

/// Integer square root (floor).
pub fn sqrt(v: u32) -> u32 {
    let mut rem = v;
    let mut root = 0u32;
    let mut bit = 1u32 << 30;
    while bit > rem {
        bit >>= 2;
    }
    while bit != 0 {
        if rem >= root + bit {
            rem -= root + bit;
            root = (root >> 1) + bit;
        } else {
            root >>= 1;
        }
        bit >>= 2;
    }
    root
}

/// GBATEK polynomial arctan (input 1.14 tangent, output 1.14-ish angle).
pub fn arctan(r0: i32) -> i32 {
    let a = (r0.wrapping_mul(r0) >> 14).wrapping_neg();
    let mut b = (0xA9i32.wrapping_mul(a) >> 14).wrapping_add(0x390);
    for c in [0x91C, 0xFB6, 0x16AA, 0x2081, 0x3651, 0xA2F9] {
        b = (b.wrapping_mul(a) >> 14).wrapping_add(c);
    }
    r0.wrapping_mul(b) >> 16
}

/// ArcTan2(x, y) -> 0..=0xFFFF.
pub fn arctan2(x: i32, y: i32) -> u32 {
    if y == 0 {
        return if x < 0 { 0x8000 } else { 0 };
    }
    if x == 0 {
        return if y < 0 { 0xC000 } else { 0x4000 };
    }
    let (ax, ay) = (x.unsigned_abs(), y.unsigned_abs());
    let r = if ax > ay || (ax == ay && !(x < 0 && y < 0)) {
        let t = arctan(y.wrapping_shl(14).wrapping_div(x));
        if x < 0 { 0x8000 + t } else { t }
    } else {
        let t = arctan(x.wrapping_shl(14).wrapping_div(y));
        if y < 0 { 0xC000 - t } else { 0x4000 - t }
    };
    r as u32 & 0xFFFF
}
