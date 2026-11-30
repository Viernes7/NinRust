//! Phase generator: key code and phase increment (F-number, block, detune, multiple).

use super::tables::{DETUNE, PM_DEPTH};

/// 5-bit key code from the F-number and block.
pub fn key_code(fnum: u16, block: u8) -> u8 {
    let f11 = ((fnum >> 10) & 1) as u8;
    let top = (fnum >> 7) & 7;
    let n3 = if f11 == 1 { top != 0 } else { top == 7 };
    ((block & 7) << 2) | (f11 << 1) | u8::from(n3)
}

/// Phase increment per sample (20-bit phase accumulator).
///
/// `pms` and `lfo_pm` (signed, -7..=7) apply the LFO vibrato to the F-number.
pub fn phase_inc(fnum: u16, block: u8, pms: u8, lfo_pm: i32, dt: u8, mul: u8) -> u32 {
    let kc = usize::from(key_code(fnum, block));
    let mut f = i32::from(fnum);
    if pms != 0 && lfo_pm != 0 {
        f += (f * PM_DEPTH[usize::from(pms & 7)] * lfo_pm) / 114_688;
    }
    let f = f.clamp(0, 0x7FF);
    let mut inc = (f << (block & 7)) >> 1;
    let dt_mag = usize::from(dt & 3);
    if dt_mag != 0 {
        let d = i32::from(DETUNE[(dt_mag - 1) * 32 + kc]);
        inc += if dt & 4 != 0 { -d } else { d };
    }
    let inc = inc.clamp(0, 0x1_FFFF) as u32;
    if mul == 0 {
        inc >> 1
    } else {
        inc * u32::from(mul)
    }
}
