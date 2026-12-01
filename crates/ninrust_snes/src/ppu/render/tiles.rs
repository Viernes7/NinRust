//! Planar tile decoding shared by backgrounds and sprites.

/// Decodes one 8-pixel row of a planar tile.
///
/// `base` is the VRAM word address of the tile, `bpp` is 2, 4 or 8 and `row`
/// is 0..=7. Plane pair `p` lives at word `base + row + 8 * p`; the low byte
/// holds the even plane and the high byte the odd one. Pixel 0 is leftmost.
pub(super) fn decode_row(vram: &[u16; 0x8000], base: usize, bpp: u8, row: usize) -> [u8; 8] {
    let mut px = [0u8; 8];
    for pair in 0..usize::from(bpp / 2) {
        let word = vram[(base + row + pair * 8) & 0x7FFF];
        for (col, p) in px.iter_mut().enumerate() {
            let bit = 7 - col;
            let lo = (word >> bit) & 1;
            let hi = (word >> (8 + bit)) & 1;
            *p |= ((lo | (hi << 1)) as u8) << (pair * 2);
        }
    }
    px
}

/// Direct colour (`bbgggrrr` pixel plus three tilemap palette bits) to BGR555.
pub(super) fn direct_color(idx: u8, pal: u8) -> u16 {
    let r = (u16::from(idx & 7) << 2) | (u16::from(pal & 1) << 1);
    let g = (u16::from(idx & 0x38) >> 1) | u16::from(pal & 2);
    let b = (u16::from(idx & 0xC0) >> 3) | u16::from(pal & 4);
    r | (g << 5) | (b << 10)
}
