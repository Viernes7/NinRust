//! Background fetch pipeline: shifters, tile fetches and scroll updates.

use super::Ppu;
use super::bus::{FetchKind, PpuBus};

impl Ppu {
    /// Everything the background pipeline does on the current dot.
    pub(super) fn background_step<B: PpuBus>(&mut self, bus: &mut B) {
        let dot = self.dot;
        if (2..=257).contains(&dot) || (321..=337).contains(&dot) {
            self.bg_lo <<= 1;
            self.bg_hi <<= 1;
            self.at_lo <<= 1;
            self.at_hi <<= 1;
        }
        if ((9..=257).contains(&dot) && dot & 7 == 1) || dot == 329 || dot == 337 {
            self.reload_shifters();
        }
        let tile_phase = (1..=256).contains(&dot) || (321..=336).contains(&dot);
        if tile_phase {
            match dot & 7 {
                1 => {
                    let addr = 0x2000 | (self.v & 0x0FFF);
                    self.nt_latch = bus.ppu_read(addr, FetchKind::Background);
                }
                3 => self.fetch_attribute(bus),
                5 => {
                    let addr = self.background_pattern_addr();
                    self.pat_lo_latch = bus.ppu_read(addr, FetchKind::Background);
                }
                7 => {
                    let addr = self.background_pattern_addr().wrapping_add(8);
                    self.pat_hi_latch = bus.ppu_read(addr, FetchKind::Background);
                }
                0 => self.increment_coarse_x(),
                _ => {}
            }
        }
        match dot {
            256 => self.increment_y(),
            257 => self.copy_horizontal(),
            280..=304 if self.scanline == self.pre_render_line => self.copy_vertical(),
            337 | 339 => {
                let addr = 0x2000 | (self.v & 0x0FFF);
                bus.ppu_read(addr, FetchKind::Background);
            }
            _ => {}
        }
    }

    /// Loads the fetched tile into the low byte of the shifters.
    fn reload_shifters(&mut self) {
        self.bg_lo = (self.bg_lo & 0xFF00) | u16::from(self.pat_lo_latch);
        self.bg_hi = (self.bg_hi & 0xFF00) | u16::from(self.pat_hi_latch);
        let lo = if self.at_latch & 1 != 0 { 0xFF } else { 0 };
        let hi = if self.at_latch & 2 != 0 { 0xFF } else { 0 };
        self.at_lo = (self.at_lo & 0xFF00) | lo;
        self.at_hi = (self.at_hi & 0xFF00) | hi;
    }

    /// Fetches the attribute byte and keeps the 2 bits for the current tile.
    fn fetch_attribute<B: PpuBus>(&mut self, bus: &mut B) {
        let v = self.v;
        let addr = 0x23C0 | (v & 0x0C00) | ((v >> 4) & 0x38) | ((v >> 2) & 0x07);
        let byte = bus.ppu_read(addr, FetchKind::Background);
        let shift = ((v >> 4) & 4) | (v & 2);
        self.at_latch = (byte >> shift) & 3;
    }

    /// Address of the low pattern byte of the latched tile.
    fn background_pattern_addr(&self) -> u16 {
        let table = u16::from(self.ctrl & 0x10) << 8;
        table | (u16::from(self.nt_latch) << 4) | ((self.v >> 12) & 7)
    }
}
