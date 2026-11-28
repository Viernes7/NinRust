//! Color special effects (alpha blending, brighten, darken).

fn chan(c: u16, s: u32) -> u32 {
    u32::from((c >> s) & 31)
}

fn pack(r: u32, g: u32, b: u32) -> u16 {
    (r | (g << 5) | (b << 10)) as u16
}

/// Alpha blend `a` (top) with `b` (below).
pub(super) fn alpha(a: u16, b: u16, eva: u32, evb: u32) -> u16 {
    let f = |s| ((chan(a, s) * eva + chan(b, s) * evb) >> 4).min(31);
    pack(f(0), f(5), f(10))
}

/// Brighten toward white by `evy`/16.
pub(super) fn brighten(c: u16, evy: u32) -> u16 {
    let f = |s| chan(c, s) + (((31 - chan(c, s)) * evy) >> 4);
    pack(f(0), f(5), f(10))
}

/// Darken toward black by `evy`/16.
pub(super) fn darken(c: u16, evy: u32) -> u16 {
    let f = |s| chan(c, s) - ((chan(c, s) * evy) >> 4);
    pack(f(0), f(5), f(10))
}
