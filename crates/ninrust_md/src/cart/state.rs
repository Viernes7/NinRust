//! Cartridge save-state serialisation (SRAM contents and `$A130F1`).

use super::{Cartridge, Ssf2Mapper};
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

    /// Writes the mapper page registers (identity when the cartridge has no mapper).
    /// Stored separately at the end of the `MegaDrive` payload (state version 3).
    pub fn save_mapper_state(&self, w: &mut StateWriter) {
        match &self.mapper {
            Some(m) => m.save_state(w),
            None => Ssf2Mapper::default().save_state(w),
        }
    }

    /// Restores [`Cartridge::save_mapper_state`]; registers are dropped without a mapper.
    pub fn load_mapper_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let mut regs = Ssf2Mapper::default();
        regs.load_state(r)?;
        if let Some(m) = &mut self.mapper {
            *m = regs;
        }
        Ok(())
    }

    /// Writes the serial EEPROM (presence flag, contents and bus state). Stored after the
    /// mapper block at the end of the `MegaDrive` payload (state version 3).
    pub fn save_eeprom_state(&self, w: &mut StateWriter) {
        match &self.eeprom {
            Some(e) => {
                w.write_bool(true);
                e.save_state(w);
            }
            None => w.write_bool(false),
        }
    }

    /// Restores [`Cartridge::save_eeprom_state`]. A state without EEPROM leaves the
    /// chip erased; one with an EEPROM that this cartridge lacks is rejected.
    pub fn load_eeprom_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        if !r.read_bool()? {
            return Ok(());
        }
        match &mut self.eeprom {
            Some(e) => e.load_state(r),
            None => Err(CoreError::StateMismatch("cartridge EEPROM".into())),
        }
    }
}
