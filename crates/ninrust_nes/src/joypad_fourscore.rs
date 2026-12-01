//! Four Score adapter: pads 3 and 4 plus the signature bits.
//!
//! Read order on `$4016`: pad 1 (8 bits), pad 3 (8 bits), signature `0001_0000`
//! (bit 19 set), then 1s. On `$4017`: pad 2, pad 4, signature `0010_0000`
//! (bit 18 set), then 1s.

use ninrust_core::InputState;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use crate::joypad::pack;

/// Signature byte in read order (bit 0 first) for each port.
const SIGNATURE: [u8; 2] = [0x08, 0x04];

/// State of the Four Score. Disabled by default; then it adds nothing to save states.
#[derive(Debug, Clone, Default)]
pub struct FourScore {
    /// Whether the adapter is plugged in.
    pub enabled: bool,
    /// Held buttons of pads 3 and 4.
    extra: [u8; 2],
    /// Latched pads 3 and 4.
    extra_shift: [u8; 2],
    /// Reads since the last latch for each port (saturating at 24).
    reads: [u8; 2],
}

impl FourScore {
    /// Updates the held buttons of players 2 and 3 (pads 3 and 4).
    pub fn set_input(&mut self, input: &InputState) {
        self.extra = [pack(input, 2), pack(input, 3)];
    }

    /// Latches the extra pads and restarts the serial position.
    pub fn latch(&mut self) {
        self.extra_shift = self.extra;
        self.reads = [0; 2];
    }

    /// Next data bit of `port`; `main` is the latched byte of pad 1 or 2.
    pub fn read(&mut self, port: usize, main: u8) -> u8 {
        let p = port & 1;
        let n = self.reads[p];
        if n >= 24 {
            return 1;
        }
        self.reads[p] = n + 1;
        match n {
            0..=7 => (main >> n) & 1,
            8..=15 => (self.extra_shift[p] >> (n - 8)) & 1,
            _ => (SIGNATURE[p] >> (n - 16)) & 1,
        }
    }

    /// Appends the state; writes nothing when the adapter is absent.
    pub fn save_state(&self, w: &mut StateWriter) {
        if !self.enabled {
            return;
        }
        for p in 0..2 {
            w.write_u8(self.extra[p]);
            w.write_u8(self.extra_shift[p]);
            w.write_u8(self.reads[p]);
        }
    }

    /// Restores the state; reads nothing when the adapter is absent.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        if !self.enabled {
            return Ok(());
        }
        for p in 0..2 {
            self.extra[p] = r.read_u8()?;
            self.extra_shift[p] = r.read_u8()?;
            self.reads[p] = r.read_u8()?.min(24);
        }
        Ok(())
    }
}
