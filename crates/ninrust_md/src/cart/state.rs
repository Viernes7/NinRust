//! Cartridge save-state serialisation (SRAM contents and `$A130F1`).

use super::Cartridge;
use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

impl Cartridge {
    /// Writes the mutable cartridge state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.sram_control);
        match &self.sram {
            Some(s) => w.write_blob(&s.data),
            None => w.write_blob(&[]),
        }
    }

    /// Restores the state written by [`Cartridge::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let ctl = r.read_u8()?;
        let blob = r.read_blob()?;
        let expected = self.sram.as_ref().map_or(0, |s| s.data.len());
        if blob.len() != expected {
            return Err(CoreError::StateMismatch("cartridge SRAM size".into()));
        }
        self.sram_control = ctl;
        if let Some(s) = &mut self.sram {
            s.data.copy_from_slice(blob);
        }
        Ok(())
    }
}
