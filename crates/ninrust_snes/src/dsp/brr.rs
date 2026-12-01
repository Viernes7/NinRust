//! BRR block decoding (9-byte blocks, 16 samples each).

use super::gauss::clamp16;

/// Header flag: last block of the sample.
pub(crate) const FLAG_END: u8 = 1;
/// Header flag: loop back to the loop address after the end block.
pub(crate) const FLAG_LOOP: u8 = 2;

/// Decodes one block. `header` is byte 0, `data` bytes 1..=8. `p1`/`p2` are
/// the two previous decoded samples (15-bit signed) and are updated.
pub(crate) fn decode_block(header: u8, data: &[u8; 8], p1: &mut i32, p2: &mut i32) -> [i16; 16] {
    let range = u32::from(header >> 4);
    let filter = (header >> 2) & 3;
    let mut out = [0i16; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        let byte = data[i / 2];
        let nib = if i % 2 == 0 { byte >> 4 } else { byte & 0x0F };
        let signed = i32::from((nib << 4) as i8 >> 4);
        // Ranges 13..=15 are invalid: they collapse to the sign only.
        let mut v = if range <= 12 {
            (signed << range) >> 1
        } else if signed < 0 {
            -2048
        } else {
            0
        };
        let a = *p1;
        let b = *p2;
        match filter {
            1 => v += a + ((-a) >> 4),
            2 => v += a * 2 + ((-a * 3) >> 5) - b + (b >> 4),
            3 => v += a * 2 + ((-a * 13) >> 6) - b + ((b * 3) >> 4),
            _ => {}
        }
        // Clip to 16 bits, then wrap to the 15-bit sample domain.
        let c = clamp16(v);
        let s = i32::from(((c << 1) as i16) >> 1);
        *p2 = *p1;
        *p1 = s;
        *slot = s as i16;
    }
    out
}
