//! Minimal stderr and file logger (std only).

use std::fs::{File, OpenOptions, create_dir_all};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{AppError, AppResult};

static LOG_FILE: OnceLock<Mutex<File>> = OnceLock::new();

/// Logs an important lifecycle event.
pub fn info(msg: &str) {
    emit(&format!("[NinRust] {msg}"));
}

/// Logs a warning.
pub fn warn(msg: &str) {
    emit(&format!("[NinRust] Warning: {msg}"));
}

/// Logs an error.
pub fn error(msg: &str) {
    emit(&format!("[NinRust] Error: {msg}"));
}

/// Creates `dir` and starts mirroring log lines to `dir/ninrust.log`.
///
/// Only the first successful call has effect.
pub fn init_file(dir: &Path) -> AppResult<()> {
    create_dir_all(dir).map_err(|e| AppError::io(dir, e))?;
    let path = dir.join("ninrust.log");
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| AppError::io(&path, e))?;
    let _ = LOG_FILE.set(Mutex::new(file));
    Ok(())
}

fn emit(line: &str) {
    eprintln!("{line}");
    if let Some(file) = LOG_FILE.get() {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut guard = file.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(guard, "{secs} {line}");
        let _ = guard.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_without_panic_and_to_file() {
        warn("before init");
        error("before init");
        let dir = std::env::temp_dir()
            .join("ninrust-tests")
            .join(format!("log-{}", std::process::id()));
        init_file(&dir).unwrap();
        info("hello");
        warn("unique-warning-text");
        let text = std::fs::read_to_string(dir.join("ninrust.log")).unwrap();
        assert!(text.contains("Warning: unique-warning-text"));
    }
}
