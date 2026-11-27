//! Extraction of a ROM from a ZIP archive held in memory.

use std::io::{Cursor, Read};

use ninrust_core::{CoreError, MAX_ROM_SIZE};

use super::detect::is_supported_extension;
use crate::error::{AppError, AppResult};

fn zip_err(e: impl ToString) -> AppError {
    AppError::Zip(e.to_string())
}

/// Extracts the first ROM (by name order) of a ZIP archive.
///
/// Returns the entry file name without directories and its bytes.
pub fn extract_rom(bytes: &[u8]) -> AppResult<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(zip_err)?;
    let mut candidates: Vec<(String, usize)> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(zip_err)?;
        let name = entry.name().to_string();
        if entry.is_dir() || name.contains("..") {
            continue;
        }
        let base = name.rsplit(['/', '\\']).next().unwrap_or("");
        let is_zip = base.to_ascii_lowercase().ends_with(".zip");
        if !is_zip && is_supported_extension(base) {
            candidates.push((name, i));
        }
    }
    candidates.sort();
    let (name, index) = candidates
        .into_iter()
        .next()
        .ok_or(AppError::NoRomInArchive)?;
    let entry = archive.by_index(index).map_err(zip_err)?;
    let declared = usize::try_from(entry.size()).unwrap_or(usize::MAX);
    if declared > MAX_ROM_SIZE {
        return Err(CoreError::RomTooLarge {
            max: MAX_ROM_SIZE,
            actual: declared,
        }
        .into());
    }
    let mut data = Vec::new();
    entry
        .take(MAX_ROM_SIZE as u64 + 1)
        .read_to_end(&mut data)
        .map_err(zip_err)?;
    if data.len() > MAX_ROM_SIZE {
        return Err(CoreError::RomTooLarge {
            max: MAX_ROM_SIZE,
            actual: data.len(),
        }
        .into());
    }
    let base = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_string();
    Ok((base, data))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    /// Builds an in-memory ZIP with the given (name, bytes) entries.
    pub fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (n, d) in entries {
            let opts =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            w.start_file(*n, opts).unwrap();
            w.write_all(d).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn picks_rom_over_txt() {
        let z = build_zip(&[("readme.txt", b"hi"), ("dir/b.nes", b"BB"), ("a.gb", b"AA")]);
        let (name, data) = extract_rom(&z).unwrap();
        assert_eq!(name, "a.gb");
        assert_eq!(data, b"AA");
    }

    #[test]
    fn no_rom_and_garbage() {
        let z = build_zip(&[("readme.txt", b"hi")]);
        assert!(matches!(extract_rom(&z), Err(AppError::NoRomInArchive)));
        assert!(matches!(
            extract_rom(b"garbage bytes"),
            Err(AppError::Zip(_))
        ));
    }
}
