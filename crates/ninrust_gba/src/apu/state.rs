//! Save-state serialization of the whole APU.

use super::Apu;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl Apu {
    /// Serializes channels, FIFOs, registers and resampler accumulators.
    pub fn save_state(&self, w: &mut StateWriter) {
        self.ch1.save(w);
        self.ch2.save(w);
        self.ch3.save(w);
        self.ch4.save(w);
        self.fifo_a.save(w);
        self.fifo_b.save(w);
        self.frame.save(w);
        self.resampler.save(w);
        w.write_bool(self.master);
        w.write_u16(self.cnt_l);
        w.write_u16(self.cnt_h);
        w.write_u16(self.bias);
    }

    /// Restores the state; fails if it was saved at another sample rate.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.ch1.load(r)?;
        self.ch2.load(r)?;
        self.ch3.load(r)?;
        self.ch4.load(r)?;
        self.fifo_a.load(r)?;
        self.fifo_b.load(r)?;
        self.frame.load(r)?;
        self.resampler.load(r)?;
        self.master = r.read_bool()?;
        self.cnt_l = r.read_u16()? & 0xFF77;
        self.cnt_h = r.read_u16()? & 0x770F;
        self.bias = r.read_u16()? & 0xC3FE;
        Ok(())
    }
}
