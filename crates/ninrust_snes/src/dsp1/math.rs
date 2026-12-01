//! Integer math helpers for the DSP-1 HLE: sine/cosine and square root.
//!
//! The sine is computed with a Taylor series in Q30 fixed point (no tables, no floats), so
//! nothing here is copied from the chip's data ROM or from other emulators.

const ONE_Q30: i64 = 1 << 30;
/// pi/2 in Q30 fixed point.
const HALF_PI_Q30: i64 = 1_686_629_713;

/// Sine of an angle in the first quadrant: `r` in `0..=16384` maps to 0..90 degrees.
/// Returns Q15 (`32767` = 1.0).
fn quarter_sine(r: i64) -> i64 {
    let x = (r * HALF_PI_Q30) >> 14;
    let x2 = (x * x) >> 30;
    let mut t = ONE_Q30;
    for d in [110, 72, 42, 20, 6] {
        t = ONE_Q30 - (((x2 * t) >> 30) / d);
    }
    let v = (x * t) >> 30;
    ((v + (1 << 14)) >> 15).min(32767)
}

/// Sine of a 16-bit angle (`0x10000` = 360 degrees), Q15 result.
pub fn sin16(angle: i32) -> i32 {
    let a = (angle & 0xFFFF) as i64;
    let r = a & 0x3FFF;
    let v = match a >> 14 {
        0 => quarter_sine(r),
        1 => quarter_sine(16384 - r),
        2 => -quarter_sine(r),
        _ => -quarter_sine(16384 - r),
    };
    v as i32
}

/// Cosine of a 16-bit angle, Q15 result.
pub fn cos16(angle: i32) -> i32 {
    sin16(angle.wrapping_add(0x4000))
}

/// Integer square root (floor).
pub fn isqrt(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// Saturates a wide value to `i16`.
pub fn sat16(v: i64) -> i16 {
    v.clamp(i16::MIN as i64, i16::MAX as i64) as i16
}

/// 2D rotation used by several commands: returns `(q*sin + p*cos, q*cos - p*sin)` in Q15.
pub fn rot(angle: i32, p: i64, q: i64) -> (i64, i64) {
    let (s, c) = (sin16(angle) as i64, cos16(angle) as i64);
    ((q * s + p * c) >> 15, (q * c - p * s) >> 15)
}
