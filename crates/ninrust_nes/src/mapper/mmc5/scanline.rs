//! Scanline detection, in-frame tracking and IRQ.

use super::Mmc5;

impl Mmc5 {
    /// Leaves the in-frame state and resets the scanline tracking.
    pub(super) fn leave_frame(&mut self) {
        self.in_frame = false;
        self.scanline = 0;
        self.tile_counter = 0;
        self.nt_match = 0;
        self.last_nt_addr = 0xFFFF;
    }

    pub(super) fn watch_address(&mut self, addr: u16) {
        self.idle_cycles = 0;
        if !(0x2000..0x3F00).contains(&addr) {
            self.nt_match = 0;
            self.last_nt_addr = 0xFFFF;
            return;
        }
        if addr == self.last_nt_addr {
            self.nt_match = self.nt_match.saturating_add(1);
        } else {
            self.last_nt_addr = addr;
            self.nt_match = 1;
        }
        if self.nt_match >= 3 {
            self.nt_match = 0;
            self.last_nt_addr = 0xFFFF;
            self.start_scanline();
        }
    }

    fn start_scanline(&mut self) {
        if self.in_frame {
            self.scanline = self.scanline.wrapping_add(1);
            if self.scanline == self.irq_compare {
                self.irq_pending = true;
            }
        } else {
            self.in_frame = true;
            self.scanline = 0;
        }
        // The detecting read is the dot-1 fetch of tile 2.
        self.tile_counter = 2;
    }

    pub(super) fn tick_cpu_cycle(&mut self) {
        self.idle_cycles = self.idle_cycles.saturating_add(1);
        if self.idle_cycles >= 3 {
            self.leave_frame();
        }
    }

    pub(super) fn snoop_register(&mut self, reg: u16, value: u8) {
        match reg {
            0x2000 => self.sprites_16 = value & 0x20 != 0,
            0x2001 if value & 0x18 == 0 => self.leave_frame(),
            _ => {}
        }
    }
}
