//! ROM header inventory for a folder (--inspect). Read only.

use std::path::Path;

use ninrust_core::SystemKind;

use crate::error::{AppError, AppResult};
use crate::rom::{is_supported_extension, load_rom};

/// Facts gathered about one ROM.
#[derive(Debug, Clone)]
pub struct InspectInfo {
    /// Detected system.
    pub kind: SystemKind,
    /// ROM size in bytes (after removing any copier header).
    pub size: usize,
    /// CRC-32 of the ROM bytes.
    pub crc32: u32,
    /// Header summary (empty-ish text when no header was recognised).
    pub summary: String,
}

/// One inspected file.
#[derive(Debug, Clone)]
pub struct InspectEntry {
    /// Path relative to the inspected folder.
    pub relative_path: String,
    /// Inspection result or an error message.
    pub result: Result<InspectInfo, String>,
}

fn walk(
    root: &Path,
    dir: &Path,
    entries: &mut Vec<InspectEntry>,
    skipped: &mut usize,
) -> AppResult<()> {
    let rd = std::fs::read_dir(dir).map_err(|e| AppError::io(dir, e))?;
    let mut paths: Vec<_> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            *skipped += 1;
            continue;
        };
        if meta.is_dir() {
            // Unreadable subfolders are skipped; only the root is fatal.
            if walk(root, &path, entries, skipped).is_err() {
                *skipped += 1;
            }
        } else if meta.is_file() {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            if !name.as_deref().is_some_and(is_supported_extension) {
                *skipped += 1;
                continue;
            }
            let rel = path.strip_prefix(root).unwrap_or(&path);
            let result = load_rom(&path)
                .map_err(|e| e.to_string())
                .map(|l| InspectInfo {
                    kind: l.rom.kind(),
                    size: l.rom.len(),
                    crc32: l.rom.crc32(),
                    summary: l
                        .header
                        .as_ref()
                        .map_or_else(|| "no header recognised".to_string(), |h| h.summary()),
                });
            entries.push(InspectEntry {
                relative_path: rel.display().to_string(),
                result,
            });
        } else {
            *skipped += 1;
        }
    }
    Ok(())
}

/// Recursively inspects `dir`; returns the entries and the skipped file count.
pub fn inspect_dir(dir: &Path) -> AppResult<(Vec<InspectEntry>, usize)> {
    let mut entries = Vec::new();
    let mut skipped = 0;
    walk(dir, dir, &mut entries, &mut skipped)?;
    Ok((entries, skipped))
}

/// Formats one entry as a single report line.
pub fn format_entry(e: &InspectEntry) -> String {
    match &e.result {
        Ok(i) => format!(
            "{} | {} | {} bytes | CRC32 {:08X} | {}",
            e.relative_path,
            i.kind.display_name(),
            i.size,
            i.crc32,
            i.summary
        ),
        Err(msg) => format!("{} | ERROR: {}", e.relative_path, msg),
    }
}

/// Prints every entry and a summary line to stdout.
pub fn run(dir: &Path) -> AppResult<()> {
    let (entries, skipped) = inspect_dir(dir)?;
    for e in &entries {
        println!("{}", format_entry(e));
    }
    let errors = entries.iter().filter(|e| e.result.is_err()).count();
    println!(
        "Summary: {} ROMs, {} errors, {} skipped files",
        entries.len() - errors,
        errors,
        skipped
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::{header_gb, header_nes};

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir()
            .join("ninrust-tests")
            .join(format!("{tag}-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub")).unwrap();
        d
    }

    #[test]
    fn inspects_temp_dir() {
        let d = temp_dir("inspect");
        std::fs::write(d.join("a.nes"), header_nes::tests::synthetic(1, 1, 0, 0)).unwrap();
        std::fs::write(d.join("sub").join("b.gb"), header_gb::tests::synthetic(0)).unwrap();
        std::fs::write(d.join("notes.txt"), b"x").unwrap();
        let (entries, skipped) = inspect_dir(&d).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(skipped, 1);
        assert!(entries.iter().all(|e| e.result.is_ok()));
        assert!(format_entry(&entries[0]).contains("| NES |"));
        assert!(inspect_dir(&d.join("missing")).is_err());
    }

    #[test]
    fn formats_entries() {
        let ok = InspectEntry {
            relative_path: "a.nes".into(),
            result: Ok(InspectInfo {
                kind: SystemKind::Nes,
                size: 10,
                crc32: 0xAB,
                summary: "s".into(),
            }),
        };
        assert_eq!(
            format_entry(&ok),
            "a.nes | NES | 10 bytes | CRC32 000000AB | s"
        );
        let bad = InspectEntry {
            relative_path: "b.gb".into(),
            result: Err("boom".into()),
        };
        assert_eq!(format_entry(&bad), "b.gb | ERROR: boom");
    }

    #[test]
    #[ignore]
    fn inspect_user_roms() {
        let Ok(dir) = std::env::var("NINRUST_USER_ROMS") else {
            return;
        };
        let (entries, skipped) = inspect_dir(Path::new(&dir)).unwrap();
        let mut counts = std::collections::BTreeMap::new();
        let mut sums = std::collections::BTreeSet::new();
        for e in &entries {
            match &e.result {
                Ok(i) => {
                    *counts.entry(i.kind.display_name()).or_insert(0) += 1;
                    if matches!(
                        i.kind,
                        SystemKind::Snes | SystemKind::GameBoy | SystemKind::GameBoyColor
                    ) {
                        sums.insert(format!("{} :: {}", i.kind.display_name(), i.summary));
                    }
                }
                Err(m) => println!("ERROR {}: {m}", e.relative_path),
            }
        }
        println!("counts: {counts:?}\nskipped: {skipped}");
        for s in &sums {
            println!("SUMMARY {s}");
        }
        assert_eq!(entries.len(), 81);
        assert!(entries.iter().all(|e| e.result.is_ok()));
    }
}
