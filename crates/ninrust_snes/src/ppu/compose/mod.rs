//! Windows, priority, colour math and brightness (F9.9).
//!
//! In hi-res modes (`layers.hires`) the BG arrays hold 512 pixels: the
//! sub-screen sample of output pixel `x` is index `2x` and the main sample
//! is `2x + 1`. In pseudo-hires the sub and main screens are both 256 wide
//! and are averaged per pixel. In both cases the output is the average of
//! the sub-screen colour (no math) and the main colour (with math).

mod math;
mod priority;
#[cfg(test)]
mod tests_compose;
mod window;

use super::PpuRegs;
use super::layers::LineLayers;
use window::{COLOR_WINDOW, WindowMasks, region};

/// Composes one line of 256 RGBA pixels.
pub fn compose_line(regs: &PpuRegs, layers: &LineLayers, out: &mut [[u8; 4]; 256]) {
    let mut masks: WindowMasks = [[false; 256]; 6];
    window::build_masks(regs, &mut masks);
    let table = priority::table(regs.mode(), regs.bg3_priority(), regs.extbg());
    let hires = layers.hires;
    let average = hires || regs.pseudo_hires();
    let brightness = regs.brightness();
    let blank = regs.forced_blank();
    let fixed = regs.fixed_color();

    for (x, px) in out.iter_mut().enumerate() {
        let (main_idx, sub_idx) = if hires { (2 * x + 1, 2 * x) } else { (x, x) };
        let main = priority::pick(
            layers,
            table,
            regs.main_layers(),
            regs.main_window_layers(),
            &masks,
            x,
            main_idx,
        );
        let sub = priority::pick(
            layers,
            table,
            regs.sub_layers(),
            regs.sub_window_layers(),
            &masks,
            x,
            sub_idx,
        );
        let inside = masks[COLOR_WINDOW][x];
        let clipped = region(regs.clip_black_mode(), inside);
        let prevented = region(regs.prevent_math_mode(), inside);
        let c_main = math::apply(regs, main, layers.backdrop, sub, clipped, prevented);
        let m = math::to_rgb(c_main, brightness, blank);
        let rgb = if average {
            let s_col = sub.map_or(fixed, |p| p.color);
            let s = math::to_rgb(s_col, brightness, blank);
            [
                ((u16::from(m[0]) + u16::from(s[0])) / 2) as u8,
                ((u16::from(m[1]) + u16::from(s[1])) / 2) as u8,
                ((u16::from(m[2]) + u16::from(s[2])) / 2) as u8,
            ]
        } else {
            m
        };
        *px = [rgb[0], rgb[1], rgb[2], 255];
    }
}
