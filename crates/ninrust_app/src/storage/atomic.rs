//! Crash-safe file writes and optional reads for saves and states.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Writes `data` to `path` through a temporary sibling file and a rename, so
/// an interrupted write never leaves a truncated file. Creates the parent.
pub fn write_atomic(path: &Path, data: &[u8]) -> AppResult<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| AppError::io(dir, e))?;
    }
    let tmp = temp_path(path);
    std::fs::write(&tmp, data).map_err(|e| AppError::io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| AppError::io(path, e))
}

/// Reads a whole file; a missing file gives `Ok(None)`.
pub fn read_optional(path: &Path) -> AppResult<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(data) => Ok(Some(data)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(AppError::io(path, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_replace_and_read() {
        let dir = std::env::temp_dir()
            .join("ninrust-tests")
            .join(format!("atomic-{}", std::process::id()));
        let file = dir.join("sub").join("a.sav");
        write_atomic(&file, b"one").unwrap();
        write_atomic(&file, b"two!").unwrap();
        assert_eq!(read_optional(&file).unwrap().as_deref(), Some(&b"two!"[..]));
        assert!(!temp_path(&file).exists());
        assert_eq!(read_optional(&dir.join("missing.sav")).unwrap(), None);
    }
}
