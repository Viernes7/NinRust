//! Error types shared by all emulation cores.

use thiserror::Error;

/// Errors produced by cores and the shared container formats.
#[derive(Debug, Error)]
pub enum CoreError {
    /// The ROM header is invalid.
    #[error("Invalid ROM header: {0}")]
    InvalidHeader(String),
    /// The cartridge type is not supported.
    #[error("Unsupported cartridge: {0}")]
    UnsupportedCartridge(String),
    /// The ROM is smaller than required.
    #[error("ROM too small: expected at least {expected} bytes, got {actual}")]
    RomTooSmall {
        /// Minimum size in bytes.
        expected: usize,
        /// Actual size in bytes.
        actual: usize,
    },
    /// The ROM is larger than allowed.
    #[error("ROM too large: maximum is {max} bytes, got {actual}")]
    RomTooLarge {
        /// Maximum size in bytes.
        max: usize,
        /// Actual size in bytes.
        actual: usize,
    },
    /// The ROM contains no data.
    #[error("The ROM is empty")]
    EmptyRom,
    /// The save state does not match the running system or game.
    #[error("Save state mismatch: {0}")]
    StateMismatch(String),
    /// The save state data is damaged or truncated.
    #[error("Save state corrupted: {0}")]
    StateCorrupted(String),
    /// The replay file is damaged, truncated or of an unknown version.
    #[error("Invalid replay: {0}")]
    InvalidReplay(String),
}

/// Result alias using [`CoreError`].
pub type CoreResult<T> = Result<T, CoreError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_english() {
        assert_eq!(CoreError::EmptyRom.to_string(), "The ROM is empty");
        let e = CoreError::RomTooLarge { max: 1, actual: 2 };
        assert!(e.to_string().contains("too large"));
    }
}
