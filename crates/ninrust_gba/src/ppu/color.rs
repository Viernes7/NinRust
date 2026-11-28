//! Color conversion helpers.

/// Expands a 5-bit channel to 8 bits.
fn expand(v: u16) -> u8 {
    let v = (v & 31) as u8;
    (v << 3) | (v >> 2)
}

/// Converts a BGR555 color to opaque RGBA8888.
pub fn bgr555_to_rgba(c: u16) -> [u8; 4] {
    [expand(c), expand(c >> 5), expand(c >> 10), 255]
}
