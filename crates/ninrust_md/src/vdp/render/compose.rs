//! Priority composition and shadow/highlight (decision R7).

use super::LayerLine;
use crate::vdp::color::{Shade, cram_to_rgb};
use crate::vdp::{VdpMemory, VdpRegs};

fn opaque(p: u8) -> bool {
    p & 0x80 != 0
}

fn high(p: u8) -> bool {
    p & 0x40 != 0
}

/// Composes plane A, plane B and sprite layers into RGB pixels.
pub(super) fn compose(
    regs: &VdpRegs,
    mem: &VdpMemory,
    layers: [&LayerLine; 3],
    out: &mut [u32; 320],
) {
    let [a, b, s] = layers;
    let sh = regs.shadow_highlight();
    let bg = (regs.background_index() & 0x3F) as u8;
    let width = regs.screen_width() as usize;
    for x in 0..width {
        // Winning plane pixel: A high, B high, A low, B low, backdrop.
        let plane = [a[x], b[x]]
            .into_iter()
            .filter(|&p| opaque(p) && high(p))
            .chain([a[x], b[x]].into_iter().filter(|&p| opaque(p) && !high(p)))
            .next();
        let (mut idx, plane_hi) = match plane {
            Some(p) => (p & 0x3F, high(p)),
            None => (bg, false),
        };
        let mut shade = if sh && !plane_hi {
            Shade::Shadow
        } else {
            Shade::Normal
        };
        let sp = s[x];
        if opaque(sp) {
            let sidx = sp & 0x3F;
            if sh && sidx >= 62 {
                shade = if sidx == 62 {
                    if shade == Shade::Shadow {
                        Shade::Normal
                    } else {
                        Shade::Highlight
                    }
                } else {
                    Shade::Shadow
                };
            } else if high(sp) || !plane_hi {
                idx = sidx;
                shade = if sh && !high(sp) && sidx & 0xF != 14 && shade == Shade::Shadow {
                    Shade::Shadow
                } else {
                    Shade::Normal
                };
            }
        }
        let colour = mem.cram.get(usize::from(idx)).copied().unwrap_or(0);
        out[x] = cram_to_rgb(colour, shade);
    }
}
