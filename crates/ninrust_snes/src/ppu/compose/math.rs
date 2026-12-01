//! Colour math, averaging and brightness output.

use super::priority::Picked;
use crate::ppu::PpuRegs;

/// Layer value meaning "backdrop" (no layer visible).
pub const BACKDROP: u8 = 5;

fn channel(c: u16, shift: u32) -> i32 {
    i32::from((c >> shift) & 0x1F)
}

/// Adds or subtracts two BGR555 colours per channel with saturation,
/// optionally halving the result.
pub fn blend(a: u16, b: u16, subtract: bool, half: bool) -> u16 {
    let mut out = 0u16;
    for shift in [0u32, 5, 10] {
        let (x, y) = (channel(a, shift), channel(b, shift));
        let mut v = if subtract { x - y } else { x + y };
        if v < 0 {
            v = 0;
        }
        if half {
            v >>= 1;
        }
        out |= (v.min(31) as u16) << shift;
    }
    out
}

/// Applies colour math to the main pixel.
/// `sub` is the sub-screen pixel (`None` = backdrop → fixed colour).
/// `clipped` = forced to black by the colour window; `prevented` = math disabled.
pub fn apply(
    regs: &PpuRegs,
    main: Option<Picked>,
    backdrop: u16,
    sub: Option<Picked>,
    clipped: bool,
    prevented: bool,
) -> u16 {
    let (mut color, layer) = match main {
        Some(p) => (p.color, if p.math_ok { p.layer } else { 6 }),
        None => (backdrop, BACKDROP),
    };
    if clipped {
        color = 0;
    }
    if prevented || layer > BACKDROP || regs.math_layers() & (1 << layer) == 0 {
        return color;
    }
    let (src, fixed) = match (regs.math_uses_subscreen(), sub) {
        (true, Some(p)) => (p.color, false),
        _ => (regs.fixed_color(), true),
    };
    let half = regs.math_half() && !clipped && !(regs.math_uses_subscreen() && fixed);
    blend(color, src, regs.math_subtract(), half)
}

/// Converts BGR555 to RGB888 with the brightness applied.
pub fn to_rgb(color: u16, brightness: u8, forced_blank: bool) -> [u8; 3] {
    if forced_blank || brightness == 0 {
        return [0; 3];
    }
    let mut rgb = [0u8; 3];
    for (i, slot) in rgb.iter_mut().enumerate() {
        let c = (color >> (5 * i)) & 0x1F;
        let v = u32::from((c << 3) | (c >> 2));
        *slot = (v * (u32::from(brightness) + 1) / 16) as u8;
    }
    rgb
}
