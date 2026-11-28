//! DMA save states.

use super::Dma;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl Dma {
    /// Serializes registers, latches and the open-bus latch.
    pub fn save_state(&self, w: &mut StateWriter) {
        for c in &self.channels {
            c.save(w);
        }
        w.write_u32(self.latch);
    }

    /// Restores the state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        for c in &mut self.channels {
            c.load(r)?;
        }
        self.latch = r.read_u32()?;
        Ok(())
    }
}
