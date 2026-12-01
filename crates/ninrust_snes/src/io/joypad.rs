//! Serial joypad ports `$4016/$4017`.

use super::CpuIo;

impl CpuIo {
    /// Handles a write to `$4016`: bit 0 is the latch strobe.
    pub(super) fn strobe_write(&mut self, value: u8) {
        self.strobe = value & 1 != 0;
        if self.strobe {
            self.latch_pads();
        }
    }

    fn latch_pads(&mut self) {
        self.latched = self.joypads;
        self.shift = [0; 2];
    }

    /// Reads the data bit of pad `port` (0 or 1).
    pub(super) fn serial_read(&mut self, port: usize) -> u8 {
        if self.strobe {
            self.latch_pads();
        }
        let pos = self.shift[port];
        let bit = if pos < 16 {
            (self.latched[port] >> (15 - pos)) & 1
        } else {
            1
        };
        if !self.strobe {
            self.shift[port] = pos.saturating_add(1).min(16);
        }
        bit as u8
    }
}
