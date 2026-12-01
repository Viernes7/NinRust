//! Window masks: per layer and per pixel, whether the pixel lies in the
//! combined window area.

use crate::ppu::PpuRegs;

/// Layer index of the colour window.
pub const COLOR_WINDOW: usize = 5;

/// Per-layer window masks (`true` = inside the combined window area).
pub type WindowMasks = [[bool; 256]; 6];

/// Combines two window results with a logic code (0 OR, 1 AND, 2 XOR, 3 XNOR).
fn combine(logic: u8, a: bool, b: bool) -> bool {
    match logic & 3 {
        0 => a | b,
        1 => a & b,
        2 => a ^ b,
        _ => !(a ^ b),
    }
}

/// Fills the masks of the 6 window-capable layers (BG1-4, OBJ, colour).
pub fn build_masks(regs: &PpuRegs, out: &mut WindowMasks) {
    let (l1, r1) = regs.window1();
    let (l2, r2) = regs.window2();
    for (layer, mask) in out.iter_mut().enumerate() {
        let (e1, i1, e2, i2) = regs.window_cfg(layer);
        let logic = regs.window_logic(layer);
        for (x, slot) in mask.iter_mut().enumerate() {
            let x = x as u8;
            let w1 = (x >= l1 && x <= r1) ^ i1;
            let w2 = (x >= l2 && x <= r2) ^ i2;
            *slot = match (e1, e2) {
                (false, false) => false,
                (true, false) => w1,
                (false, true) => w2,
                (true, true) => combine(logic, w1, w2),
            };
        }
    }
}

/// Evaluates a `CGWSEL` region mode (0 never, 1 outside, 2 inside, 3 always).
pub fn region(mode: u8, inside: bool) -> bool {
    match mode & 3 {
        0 => false,
        1 => !inside,
        2 => inside,
        _ => true,
    }
}
