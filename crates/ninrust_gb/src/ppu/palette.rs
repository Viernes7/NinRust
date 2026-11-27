//! DMG palette handling: shade lookup and the RGBA output colours.

/// RGBA colour for each DMG shade (0 = white ... 3 = black).
pub const DMG_SHADES: [[u8; 4]; 4] = [
    [0xFF, 0xFF, 0xFF, 0xFF],
    [0xAA, 0xAA, 0xAA, 0xFF],
    [0x55, 0x55, 0x55, 0xFF],
    [0x00, 0x00, 0x00, 0xFF],
];

/// Maps a 2-bit colour index through a BGP/OBP register to a shade 0-3.
pub fn map_color(palette: u8, color: u8) -> u8 {
    (palette >> ((color & 3) * 2)) & 3
}

/// Converts an RGB555 colour to RGBA, expanding each 5-bit channel `c` to
/// `(c << 3) | (c >> 2)`.
pub fn rgb555_to_rgba(color: u16) -> [u8; 4] {
    let expand = |c: u16| ((c << 3) | (c >> 2)) as u8;
    [
        expand(color & 0x1F),
        expand((color >> 5) & 0x1F),
        expand((color >> 10) & 0x1F),
        0xFF,
    ]
}
