//! Light gun glue: beam position, HV latch and level 2 interrupt.

use super::Bus;
use ninrust_core::state_format::{StateReader, StateWriter};
use ninrust_core::{CoreResult, PointerState};

/// MCLK per output pixel (H40 pixel clock MCLK/8; H32 lines are stretched).
const MCLK_PER_PIXEL: u32 = 8;
/// Calibration: MCLK between the beam reaching the aimed pixel and the
/// sensor firing (photodiode response plus the VDP latch delay). Three
/// pixels; see the F8.11c report for how it was chosen.
pub const GUN_LATCH_DELAY_MCLK: u32 = 24;
/// Calibration for 32-cell mode (256 pixels): MCLK added to the aimed column
/// before the HV counter is latched. Games are calibrated against the H counter
/// of a real console, where the first visible pixel of an H32 line reads about
/// 22 counts, not 0. Lethal Enforcers II plays in this mode and, without the
/// offset, every shot landed about 50 pixels left of the pointer (its default
/// aim calibration maps H to x as `2 * H - 48`).
pub const GUN_H32_X_OFFSET_MCLK: u32 = 440;

/// H32 aim offset (MCLK) for the game with these header fields: Lethal
/// Enforcers II ("GUN FIGHTERS", T-95136) needs `GUN_H32_X_OFFSET_MCLK`; the
/// other Justifier games (Lethal Enforcers) read x = 2 * H directly.
pub fn gun_h32_x_offset_mclk(product_code: &str, overseas_title: &str) -> u32 {
    if product_code.contains("T-95136") || overseas_title.contains("GUN FIGHTERS") {
        GUN_H32_X_OFFSET_MCLK
    } else {
        0
    }
}

impl Bus {
    /// Applies the pointer to the Justifier (buttons) for the next frame.
    pub fn set_pointer(&mut self, pointer: PointerState) {
        self.pointer = pointer;
        if let Some(g) = self.io.justifier_mut() {
            g.set_buttons(pointer.trigger, pointer.start);
        }
    }

    /// Call right after a line starts: when the beam draws the aimed line the
    /// sensor fires, the VDP latches HV and the level 2 interrupt is raised.
    pub fn update_light_gun(&mut self) {
        let blue = self.io.blue_gun_selected();
        let Some(gun) = self.io.justifier_mut() else {
            return;
        };
        gun.set_sensor(false);
        let p = self.pointer;
        let line = self.vdp.current_line();
        if !blue || !p.on_screen || p.y != line || line >= self.vdp.active_lines() {
            return;
        }
        if let Some(g) = self.io.justifier_mut() {
            g.set_sensor(true);
        }
        let offset = if self.vdp.regs().h40() {
            0
        } else {
            self.gun_h32_x_offset
        };
        let mclk = (u32::from(p.x) * MCLK_PER_PIXEL)
            .saturating_add(GUN_LATCH_DELAY_MCLK)
            .saturating_add(offset);
        let ext = self.io.th_interrupt_enabled(1);
        self.vdp.light_gun_hit(mclk, ext);
    }
}

impl Bus {
    /// Serialises the last pointer (state version 2 trailer).
    pub fn save_pointer(&self, w: &mut StateWriter) {
        let p = self.pointer;
        w.write_u16(p.x);
        w.write_u16(p.y);
        w.write_bool(p.on_screen);
        w.write_bool(p.trigger);
        w.write_bool(p.start);
    }

    /// Restores the last pointer (state version 2 trailer).
    pub fn load_pointer(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.pointer = PointerState {
            x: r.read_u16()?,
            y: r.read_u16()?,
            on_screen: r.read_bool()?,
            trigger: r.read_bool()?,
            start: r.read_bool()?,
        };
        Ok(())
    }
}
