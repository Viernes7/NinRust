//! Bus save states.

use super::Bus;
use crate::cpu::bus::InterruptLines;
use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

/// Marks the PAL trailer appended after the version-1 bus payload.
const PAL_TRAILER_TAG: u8 = 0x50;

fn write_lines(w: &mut StateWriter, l: InterruptLines) {
    w.write_bool(l.nmi);
    w.write_bool(l.irq);
}

fn read_lines(r: &mut StateReader) -> CoreResult<InterruptLines> {
    Ok(InterruptLines {
        nmi: r.read_bool()?,
        irq: r.read_bool()?,
    })
}

impl Bus {
    /// Serializes RAM, every component and the bus bookkeeping.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_blob(&self.ram);
        self.ppu.save_state(w);
        self.apu.save_state(w);
        self.cart.save_state(w);
        self.pads.save_state(w);
        w.write_u8(self.open_bus);
        w.write_u64(self.cycles);
        w.write_bool(self.nmi_latch);
        w.write_bool(self.nmi_prev);
        write_lines(w, self.prev);
        write_lines(w, self.cur);
        // PAL states carry a trailer with the dot accumulator phase; NTSC states
        // stay byte-identical to version-1 files written before PAL existed.
        if self.region.is_pal() {
            w.write_u8(PAL_TRAILER_TAG);
            w.write_u8(self.dot_rem);
        }
    }

    /// Restores the state written by [`Bus::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let ram = r.read_blob()?;
        if ram.len() != self.ram.len() {
            return Err(CoreError::StateMismatch("Invalid RAM size.".to_string()));
        }
        self.ram.copy_from_slice(ram);
        self.ppu.load_state(r)?;
        self.apu.load_state(r)?;
        self.cart.load_state(r)?;
        self.pads.load_state(r)?;
        self.open_bus = r.read_u8()?;
        self.cycles = r.read_u64()?;
        self.nmi_latch = r.read_bool()?;
        self.nmi_prev = r.read_bool()?;
        self.prev = read_lines(r)?;
        self.cur = read_lines(r)?;
        // A state of the other region loads too (this bus keeps its own region);
        // only a PAL trailer read by a PAL bus restores the dot phase.
        self.dot_rem = 0;
        if r.remaining() >= 2 {
            let tag = r.read_u8()?;
            let rem = r.read_u8()?;
            if tag == PAL_TRAILER_TAG && self.region.is_pal() {
                self.dot_rem = rem % 5;
            }
        }
        Ok(())
    }
}
