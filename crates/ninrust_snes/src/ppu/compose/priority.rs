//! Priority tables and per-pixel layer selection.

use super::window::WindowMasks;
use crate::ppu::layers::LineLayers;

/// Table entry: `(layer, priority)`; layer 0-3 BG1-4, 4 OBJ.
/// Priority 0/1 for BGs, 0..=3 for sprites, `ANY` matches every BG priority.
type Entry = (u8, u8);
const ANY: u8 = 2;

const S3: Entry = (4, 3);
const S2: Entry = (4, 2);
const S1: Entry = (4, 1);
const S0: Entry = (4, 0);

const MODE0: [Entry; 12] = [
    S3,
    (0, 1),
    (1, 1),
    S2,
    (0, 0),
    (1, 0),
    S1,
    (2, 1),
    (3, 1),
    S0,
    (2, 0),
    (3, 0),
];
const MODE1: [Entry; 10] = [
    S3,
    (0, 1),
    (1, 1),
    S2,
    (0, 0),
    (1, 0),
    S1,
    (2, 1),
    S0,
    (2, 0),
];
const MODE1_BG3: [Entry; 10] = [
    (2, 1),
    S3,
    (0, 1),
    (1, 1),
    S2,
    (0, 0),
    (1, 0),
    S1,
    S0,
    (2, 0),
];
const MODE2_6: [Entry; 8] = [S3, (0, 1), S2, (1, 1), S1, (0, 0), S0, (1, 0)];
const MODE7: [Entry; 5] = [S3, S2, S1, (0, ANY), S0];
const MODE7_EXTBG: [Entry; 7] = [S3, S2, (1, 1), S1, (0, ANY), S0, (1, 0)];

/// Returns the front-to-back table for the current mode.
pub fn table(mode: u8, bg3_priority: bool, extbg: bool) -> &'static [Entry] {
    match mode {
        0 => &MODE0,
        1 if bg3_priority => &MODE1_BG3,
        1 => &MODE1,
        7 if extbg => &MODE7_EXTBG,
        7 => &MODE7,
        _ => &MODE2_6,
    }
}

/// Result of a screen pixel: colour, source layer (0-3 BG, 4 OBJ, 5 none)
/// and whether colour math may use it (sprite palettes 4-7 only).
#[derive(Clone, Copy)]
pub struct Picked {
    pub color: u16,
    pub layer: u8,
    pub math_ok: bool,
}

/// Picks the visible top layer at output position `x` for a screen.
/// `bg_idx` is the index into the BG arrays (`x` or `2x` / `2x+1` in hires).
/// `layer_mask`/`window_mask` come from `TM`/`TMW` or `TS`/`TSW`.
/// Returns `None` when nothing is visible (backdrop).
pub fn pick(
    layers: &LineLayers,
    table: &[Entry],
    layer_mask: u8,
    window_mask: u8,
    masks: &WindowMasks,
    x: usize,
    bg_idx: usize,
) -> Option<Picked> {
    for &(layer, prio) in table {
        let l = layer as usize;
        if layer_mask & (1 << l) == 0 || (window_mask & (1 << l) != 0 && masks[l][x]) {
            continue;
        }
        let px = if l == 4 {
            layers.obj[x]
        } else {
            layers.bg[l][bg_idx]
        };
        if !px.opaque || (prio != ANY && px.priority.min(3) != prio) {
            continue;
        }
        let math_ok = l != 4 || px.math;
        return Some(Picked {
            color: px.color,
            layer,
            math_ok,
        });
    }
    None
}
