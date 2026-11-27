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
