//! ROM image normalisation: plain binary or interleaved SMD dumps.

use super::header::MdHeader;
use ninrust_core::error::{CoreError, CoreResult};

/// Maximum supported ROM size (10 MiB: SSF II and PSolar).
pub const MAX_ROM: usize = 0xA0_0000;
const SMD_HEADER: usize = 512;
const SMD_BLOCK: usize = 16 * 1024;

fn deinterleave(data: &[u8]) -> Vec<u8> {
    let body = &data[SMD_HEADER..];
    let mut out = Vec::with_capacity(body.len());
    for block in body.chunks_exact(SMD_BLOCK) {
        let (odd, even) = block.split_at(SMD_BLOCK / 2);
        for (e, o) in even.iter().zip(odd) {
            out.push(*e);
            out.push(*o);
        }
    }
    out
}

/// Returns a plain binary ROM image, converting SMD dumps when detected.
pub fn normalize(data: &[u8]) -> CoreResult<Vec<u8>> {
    if data.is_empty() {
        return Err(CoreError::EmptyRom);
    }
    let plain_ok = MdHeader::has_sega_marker(data);
    let smd_shape = data.len() > SMD_HEADER && (data.len() - SMD_HEADER) % SMD_BLOCK == 0;
    // Plain with marker -> plain. Otherwise try SMD: accepted when the converted image
    // carries the marker; a dump with neither is kept as a plain ROM (not an error).
    let rom = if !plain_ok && smd_shape {
        let converted = deinterleave(data);
        if MdHeader::has_sega_marker(&converted) {
            converted
        } else {
            data.to_vec()
        }
    } else {
        data.to_vec()
    };
    if rom.len() > MAX_ROM {
        return Err(CoreError::RomTooLarge {
            max: MAX_ROM,
            actual: rom.len(),
        });
    }
    Ok(rom)
}
