//! Per-line scheduler (T4): HDMA, line drawing, 65C816, APU catch-up.

use super::Snes;
use crate::bus::LINE_MCLK;

/// MCLK position in the line where H-blank starts (H = 274).
const HBLANK_START: u32 = 274 * 4;
/// Last visible line.
const LAST_VISIBLE: u16 = 224;

impl Snes {
    /// Runs every line of one frame.
    pub(crate) fn run_frame_lines(&mut self) {
        for line in 0..self.region.lines() {
            self.run_line(line);
        }
    }

    fn run_line(&mut self, line: u16) {
        self.bus.begin_line(line);
        if line == 0 {
            self.bus.ppu.start_frame();
            self.bus.run_hdma_init();
        }
        if line == self.bus.ppu.vblank_line() {
            self.bus.ppu.start_vblank();
        }
        if (1..=LAST_VISIBLE).contains(&line) {
            self.bus.run_hdma_line();
            self.bus.ppu.render_line(line);
        }
        self.run_cpu();
        self.bus.catch_up_apu();
    }

    /// Runs the 65C816 until the line's MCLK budget is spent. While `WAI`
    /// waits, each step costs one internal cycle, so the H/V IRQ and the NMI
    /// are still seen at their exact position; `STP` skips to the line end.
    fn run_cpu(&mut self) {
        while self.bus.mclk_in_line < LINE_MCLK {
            if self.cpu.stopped() {
                let rest = LINE_MCLK - self.bus.mclk_in_line;
                self.bus.add_time(rest);
                break;
            }
            let h_before = self.bus.h_counter();
            self.cpu.step(&mut self.bus);
            let h_after = self.bus.h_counter();
            let line = self.bus.line;
            self.bus
                .io
                .set_hblank(self.bus.mclk_in_line >= HBLANK_START);
            self.bus.io.check_irq(h_before, h_after, line);
        }
    }
}
