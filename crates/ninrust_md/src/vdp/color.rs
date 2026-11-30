//! CRAM colour to RGB conversion with normal, shadow and highlight levels.

/// Normal intensity levels (3-bit channel to 8 bits).
pub const LEVELS_NORMAL: [u8; 8] = [0, 52, 87, 116, 144, 172, 206, 255];
/// Shadow intensity levels.
pub const LEVELS_SHADOW: [u8; 8] = [0, 29, 52, 70, 87, 101, 116, 130];
/// Highlight intensity levels.
pub const LEVELS_HIGHLIGHT: [u8; 8] = [130, 144, 158, 172, 187, 206, 228, 255];

/// Brightness variant selected by shadow/highlight mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shade {
    /// Normal intensity.
    Normal,
    /// Darkened (shadow).
    Shadow,
    /// Brightened (highlight).
    Highlight,
}

/// Converts a CRAM colour (`0000BBB0GGG0RRR0`) to `0x00RRGGBB`.
pub fn cram_to_rgb(colour: u16, shade: Shade) -> u32 {
    let levels = match shade {
        Shade::Normal => &LEVELS_NORMAL,
        Shade::Shadow => &LEVELS_SHADOW,
        Shade::Highlight => &LEVELS_HIGHLIGHT,
    };
    let level = |shift: u16| u32::from(levels[usize::from((colour >> shift) & 7)]);
    (level(1) << 16) | (level(5) << 8) | level(9)
}
