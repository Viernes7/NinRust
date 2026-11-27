//! Master palette (the NTSC one is used for both regions) and PPUMASK color effects.

/// NTSC RGB values for palette indices 0x00-0x3F.
const NTSC: [u32; 64] = [
    0x666666, 0x002A88, 0x1412A7, 0x3B00A4, 0x5C007E, 0x6E0040, 0x6C0600, 0x561D00, 0x333500,
    0x0B4800, 0x005200, 0x004F08, 0x00404D, 0x000000, 0x000000, 0x000000, 0xADADAD, 0x155FD9,
    0x4240FF, 0x7527FE, 0xA01ACC, 0xB71E7B, 0xB53120, 0x994E00, 0x6B6D00, 0x388700, 0x0C9300,
    0x008F32, 0x007C8D, 0x000000, 0x000000, 0x000000, 0xFFFEFF, 0x64B0FF, 0x9290FF, 0xC676FF,
    0xF36AFF, 0xFE6ECC, 0xFE8170, 0xEA9E22, 0xBCBE00, 0x88D800, 0x5CE430, 0x45E082, 0x48CDDE,
    0x4F4F4F, 0x000000, 0x000000, 0xFFFEFF, 0xC0DFFF, 0xD3D2FF, 0xE8C8FF, 0xFBC2FF, 0xFEC4EA,
    0xFECCC5, 0xF7D8A5, 0xE4E594, 0xCFEF96, 0xBDF4AB, 0xB3F3CC, 0xB5EBF2, 0xB8B8B8, 0x000000,
    0x000000,
];

/// Converts a palette RAM value to RGBA, applying grayscale (PPUMASK bit 0)
/// and color emphasis (bits 5-7: red, green, blue). Emphasis dims the other
/// two channels to 75 % (simple approximation). On the PAL 2C07 the red and
/// green emphasis bits (5 and 6) are swapped.
pub(super) fn rgba(index: u8, mask: u8, pal: bool) -> [u8; 4] {
    let index = if mask & 1 != 0 {
        index & 0x30
    } else {
        index & 0x3F
    };
    let rgb = NTSC.get(usize::from(index)).copied().unwrap_or(0);
    let mut c = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
    let bits = if pal {
        [0x40u8, 0x20, 0x80]
    } else {
        [0x20u8, 0x40, 0x80]
    };
    for (channel, bit) in bits.into_iter().enumerate() {
        if mask & bit != 0 {
            for (i, value) in c.iter_mut().enumerate() {
                if i != channel {
                    *value = (u16::from(*value) * 3 / 4) as u8;
                }
            }
        }
    }
    [c[0], c[1], c[2], 255]
}
