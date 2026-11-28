//! Save-state glue for the cartridge.

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

use super::{Backup, Cartridge, SRAM_SIZE};

pub(super) fn save(c: &Cartridge, w: &mut StateWriter) {
    w.write_u8(c.kind.to_u8());
    match &c.backup {
        Backup::None => {}
        Backup::Sram(ram) => w.write_blob(ram),
        Backup::Flash(f) => f.save_state(w),
        Backup::Eeprom(e) => e.save_state(w),
    }
}

pub(super) fn load(c: &mut Cartridge, r: &mut StateReader) -> CoreResult<()> {
    if r.read_u8()? != c.kind.to_u8() {
        return Err(CoreError::StateMismatch("save memory type differs".into()));
    }
    match &mut c.backup {
        Backup::None => {}
        Backup::Sram(ram) => {
            let blob = r.read_blob()?;
            if blob.len() != SRAM_SIZE {
                return Err(CoreError::StateCorrupted("bad SRAM size".into()));
            }
            ram.copy_from_slice(blob);
        }
        Backup::Flash(f) => f.load_state(r)?,
        Backup::Eeprom(e) => e.load_state(r)?,
    }
    c.dirty = true;
    Ok(())
}
