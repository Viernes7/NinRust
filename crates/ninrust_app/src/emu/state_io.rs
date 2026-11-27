//! Save-state files: writing and restoring a system's state.

use std::path::Path;

use ninrust_core::System;

use crate::error::AppResult;
use crate::storage::atomic::{read_optional, write_atomic};

/// Writes the system state to `path` atomically.
pub fn save_to(system: &dyn System, path: &Path) -> AppResult<()> {
    write_atomic(path, &system.save_state())
}

/// Restores the state stored at `path`. `Ok(false)` when the file is missing.
pub fn load_from(system: &mut dyn System, path: &Path) -> AppResult<bool> {
    let Some(data) = read_optional(path)? else {
        return Ok(false);
    };
    system.load_state(&data)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ninrust_core::{InputState, TestPatternSystem};

    fn file(name: &str) -> std::path::PathBuf {
        std::env::temp_dir()
            .join("ninrust-tests")
            .join(format!("state-{}", std::process::id()))
            .join(name)
    }

    #[test]
    fn round_trip() {
        let path = file("a.state");
        let mut a = TestPatternSystem::new();
        let input = InputState::new();
        for _ in 0..5 {
            a.run_frame(&input);
        }
        save_to(&a, &path).unwrap();
        let mut b = TestPatternSystem::new();
        assert!(load_from(&mut b, &path).unwrap());
        assert_eq!(a.save_state(), b.save_state());
    }

    #[test]
    fn missing_file_is_false() {
        let mut s = TestPatternSystem::new();
        assert!(!load_from(&mut s, &file("missing.state")).unwrap());
    }

    #[test]
    fn corrupt_file_is_error() {
        let path = file("bad.state");
        write_atomic(&path, b"garbage").unwrap();
        let mut s = TestPatternSystem::new();
        assert!(load_from(&mut s, &path).is_err());
    }
}
