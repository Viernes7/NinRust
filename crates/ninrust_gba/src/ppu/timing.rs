//! Dot counter, line/frame sequencing and the events it raises.

use super::Ppu;

/// Cycles per scanline.
pub const LINE_CYCLES: u32 = 1232;
/// Cycle within a line at which HBlank starts.
pub const HBLANK_START: u32 = 1006;
/// Lines per frame.
pub const TOTAL_LINES: u32 = 228;
/// Visible lines.
pub const VISIBLE_LINES: u32 = 160;
/// Cycles per frame.
pub const FRAME_CYCLES: u32 = LINE_CYCLES * TOTAL_LINES;

/// Events raised while advancing the PPU.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PpuEvents {
    /// HBlank started (any line).
    pub hblank: bool,
    /// HBlank started on a visible line (HBlank DMA trigger).
    pub hblank_dma: bool,
    /// Line 160 started.
    pub vblank: bool,
    /// A frame was completed (same moment as `vblank`).
    pub frame_done: bool,
    /// HBlank IRQ requested.
    pub irq_hblank: bool,
    /// VBlank IRQ requested.
    pub irq_vblank: bool,
    /// VCOUNT-match IRQ requested.
    pub irq_vcount: bool,
}

impl PpuEvents {
    fn merge(&mut self, o: PpuEvents) {
        self.hblank |= o.hblank;
        self.hblank_dma |= o.hblank_dma;
        self.vblank |= o.vblank;
        self.frame_done |= o.frame_done;
        self.irq_hblank |= o.irq_hblank;
        self.irq_vblank |= o.irq_vblank;
        self.irq_vcount |= o.irq_vcount;
    }
}

impl Ppu {
    /// Current line (VCOUNT).
    pub fn vcount(&self) -> u32 {
        self.line
    }

    /// Cycle within the current line.
    pub fn line_cycle(&self) -> u32 {
        self.cycle
    }

    /// Completed frames since power on.
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// Advances the PPU by `cycles`, returning the OR of every event crossed.
    pub fn step(&mut self, cycles: u32) -> PpuEvents {
        let mut ev = PpuEvents::default();
        let mut left = cycles;
        while left > 0 {
            let target = if self.cycle < HBLANK_START {
                HBLANK_START
            } else {
                LINE_CYCLES
            };
            let n = left.min(target - self.cycle);
            self.cycle += n;
            left -= n;
            if self.cycle == HBLANK_START && n > 0 && target == HBLANK_START {
                ev.merge(self.start_hblank());
            } else if self.cycle == LINE_CYCLES {
                ev.merge(self.start_line());
            }
        }
        ev
    }

    fn start_hblank(&mut self) -> PpuEvents {
        let mut ev = PpuEvents {
            hblank: true,
            irq_hblank: self.regs[2] & 0x10 != 0,
            ..PpuEvents::default()
        };
        if self.line < VISIBLE_LINES {
            ev.hblank_dma = true;
            self.render_line(self.line as usize);
        }
        ev
    }

    fn start_line(&mut self) -> PpuEvents {
        self.cycle = 0;
        self.line += 1;
        let mut ev = PpuEvents::default();
        if self.line == TOTAL_LINES {
            self.line = 0;
        }
        if self.line == VISIBLE_LINES {
            ev.vblank = true;
            ev.frame_done = true;
            ev.irq_vblank = self.regs[2] & 0x08 != 0;
            self.frame_count += 1;
            self.latch_references();
        }
        if self.line == u32::from(self.regs[2] >> 8) && self.regs[2] & 0x20 != 0 {
            ev.irq_vcount = true;
        }
        ev
    }
}
