//! Save-state helpers shared by the Game Boy components.

use ninrust_core::{CoreError, CoreResult, StateReader};

/// Reads a length-prefixed blob into `out`; the stored length must match exactly.
pub(crate) fn read_blob_exact(r: &mut StateReader<'_>, out: &mut [u8]) -> CoreResult<()> {
    let data = r.read_blob()?;
    if data.len() != out.len() {
        return Err(CoreError::StateCorrupted(format!(
            "Expected a block of {} bytes, found {}.",
            out.len(),
            data.len()
        )));
    }
    out.copy_from_slice(data);
    Ok(())
}
