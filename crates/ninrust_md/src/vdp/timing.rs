//! Per-line timing, interrupts, status and HV counter.

use super::render::render_line;
use super::{FRAME_WIDTH, Vdp};

/// Events produced when a line starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LineEvents {
    /// A V-int (level 6) was raised (V-int enabled in register 1).
    pub vint: bool,
    /// An H-int (level 4) was raised (H-int enabled in register 0).
    pub hint: bool,
    /// The Z80 INT line should pulse (V-blank start).
    pub z80_int: bool,
    /// The last line of the frame started.
    pub frame_done: bool,
}

impl Vdp {
    /// Advances to the next line, drawing it when active.
    pub fn start_line(&mut self) -> LineEvents {
        let mut ev = LineEvents::default();
        let total = self.lines_per_frame();
        self.line = (self.line + 1) % total;
        self.gun_hv = None;
        let active = self.active_lines();
        self.dma_tick_line();
        if self.line == 0 {
            self.vint_flag = false;
            self.hint_counter = self.regs.hint_interval();
            let interlaced = self.regs.interlace_mode() != 0;
            self.odd_frame = interlaced && !self.odd_frame;
        }
        if self.line < active {
            self.draw_line();
            if self.hint_counter == 0 {
                self.hint_counter = self.regs.hint_interval();
                if self.regs.hint_enabled() {
                    self.hint_irq = true;
                    ev.hint = true;
                }
            } else {
                self.hint_counter -= 1;
            }
        } else {
            self.hint_counter = self.regs.hint_interval();
        }
        if self.line == active {
            self.vint_flag = true;
            ev.z80_int = true;
            if self.regs.vint_enabled() {
                self.vint_irq = true;
                ev.vint = true;
            }
        }
        ev.frame_done = self.line == total - 1;
        ev
    }

    fn draw_line(&mut self) {
        let mut buf = [0u32; 320];
        let flags = render_line(&self.regs, &self.mem, self.line, &mut buf);
        self.sprite_overflow |= flags.sprite_overflow;
        self.sprite_collision |= flags.sprite_collision;
        let width = self.regs.screen_width() as usize;
        let y = u32::from(self.line);
        for x in 0..FRAME_WIDTH {
            // H32 lines are stretched 256 -> 320 (pattern 4 -> 5).
            let sx = if width == 256 {
                x as usize * 4 / 5
            } else {
                x as usize
            };
            let rgb = buf.get(sx).copied().unwrap_or(0);
            let px = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255];
            self.frame.set_pixel(x, y, px);
        }
    }

    /// Reads the status register; clears the sprite flags and pending command.
    pub fn read_status(&mut self, mclk_in_line: u32) -> u16 {
        self.pending = false;
        let dma = self.dma_remaining > 0;
        let mut s = 0u16;
        s |= u16::from(!dma) << 9;
        s |= u16::from(dma) << 8;
        s |= u16::from(self.vint_flag) << 7;
        s |= u16::from(self.sprite_overflow) << 6;
        s |= u16::from(self.sprite_collision) << 5;
        s |= u16::from(self.odd_frame) << 4;
        s |= u16::from(self.blanking()) << 3;
        s |= u16::from(mclk_in_line >= self.hblank_start()) << 2;
        s |= u16::from(dma) << 1;
        s |= u16::from(self.pal);
        self.sprite_overflow = false;
        self.sprite_collision = false;
        s
    }

    /// MCLK position in the line where H-blank starts.
    fn hblank_start(&self) -> u32 {
        2560
    }

    /// Reads the HV counter (V in the high byte, H in the low byte).
    pub fn read_hv(&self, mclk_in_line: u32) -> u16 {
        match (self.hv_latched, self.gun_hv) {
            (Some(v), _) if self.regs.hv_latch_enabled() => v,
            (_, Some(v)) => v,
            _ => self.live_hv(mclk_in_line),
        }
    }

    /// Free-running HV counter at `mclk_in_line` (ignores the latch).
    pub(crate) fn live_hv(&self, mclk_in_line: u32) -> u16 {
        let mclk = mclk_in_line.min(3419);
        let h = if self.regs.h40() {
            let h = mclk * 211 / 3420;
            if h > 0xB6 { h + 0x2D } else { h }
        } else {
            let h = mclk / 20;
            if h > 0x93 { h + 0x55 } else { h }
        };
        let line = u32::from(self.line);
        let v = if !self.pal {
            if line > 0xEA { line - 6 } else { line }
        } else {
            let limit = if self.regs.v30_requested() {
                0x10A
            } else {
                0x102
            };
            if line > limit { line + 0xC7 } else { line }
        };
        (((v & 0xFF) << 8) | (h & 0xFF)) as u16
    }
}
