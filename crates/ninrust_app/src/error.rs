//! Application-level error type shared by every frontend module.

use std::path::PathBuf;

use ninrust_core::CoreError;
use thiserror::Error;

/// Errors produced by the desktop frontend (I/O, parsing, devices, usage).
#[derive(Debug, Error)]
pub enum AppError {
    /// A file or folder could not be read or written.
    #[error("Cannot access \"{path}\": {source}")]
    Io {
        /// Path involved in the failed operation.
        path: PathBuf,
        /// Underlying operating system error.
        #[source]
        source: std::io::Error,
    },
    /// An emulation core rejected the ROM, state or save data.
    #[error(transparent)]
    Core(#[from] CoreError),
    /// A ZIP archive is invalid or could not be decompressed.
    #[error("Invalid ZIP archive: {0}")]
    Zip(String),
    /// A ZIP archive does not contain any supported ROM.
    #[error("The archive does not contain a supported ROM.")]
    NoRomInArchive,
    /// The system of a ROM could not be identified.
    #[error("Unknown or unsupported ROM: {0}")]
    UnknownSystem(String),
    /// The ROM belongs to a system whose core is not available yet.
    #[error("No emulation core is available for {0} yet.")]
    CoreUnavailable(String),
    /// The configuration file could not be parsed or written.
    #[error("Configuration error: {0}")]
    Config(String),
    /// The audio device could not be opened or failed while playing.
    #[error("Audio error: {0}")]
    Audio(String),
    /// The window or graphics context could not be created.
    #[error("Video error: {0}")]
    Video(String),
    /// Invalid command-line usage.
    #[error("{0}")]
    Usage(String),
}

impl AppError {
    /// Builds an [`AppError::Io`] from a path and an I/O error.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}

/// Result alias used across the frontend.
pub type AppResult<T> = Result<T, AppError>;
