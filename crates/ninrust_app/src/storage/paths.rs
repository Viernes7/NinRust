//! Locations of the application data folders and file-name sanitizing.

use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

/// Name of the application data folder.
pub const APP_DIR_NAME: &str = "NinRust";

const MAX_STEM_CHARS: usize = 120;
const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Resolved application folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    root: PathBuf,
    saves_dir: PathBuf,
}

impl AppPaths {
    /// Builds the paths from `%APPDATA%`, falling back to the executable folder.
    pub fn from_env() -> AppResult<Self> {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return Ok(Self::with_root(PathBuf::from(appdata).join(APP_DIR_NAME)));
        }
        let exe = std::env::current_exe().ok();
        match exe.as_deref().and_then(Path::parent) {
            Some(dir) => Ok(Self::with_root(dir.join("NinRust-data"))),
            None => Err(AppError::Config(
                "Cannot determine the user data folder.".to_string(),
            )),
        }
    }

    /// Builds the paths under an explicit root (used by tests).
    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let saves_dir = root.join("saves");
        Self { root, saves_dir }
    }

    /// Application data root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Path of `config.toml`.
    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    /// Folder for battery saves.
    pub fn saves_dir(&self) -> &Path {
        &self.saves_dir
    }

    /// Folder for save states.
    pub fn states_dir(&self) -> PathBuf {
        self.root.join("states")
    }

    /// Folder for log files.
    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// Overrides the saves folder (from `paths.saves_dir`).
    pub fn set_saves_dir(&mut self, dir: PathBuf) {
        self.saves_dir = dir;
    }

    /// Creates the root, saves, states and logs folders.
    pub fn ensure_dirs(&self) -> AppResult<()> {
        let dirs = [
            self.root.clone(),
            self.saves_dir.clone(),
            self.states_dir(),
            self.replays_dir(),
            self.logs_dir(),
        ];
        for dir in dirs {
            std::fs::create_dir_all(&dir).map_err(|e| AppError::io(&dir, e))?;
        }
        Ok(())
    }

    /// Battery save path for a ROM stem.
    pub fn battery_file(&self, rom_stem: &str) -> PathBuf {
        self.saves_dir
            .join(format!("{}.sav", sanitize_file_stem(rom_stem)))
    }

    /// Save-state path for a ROM stem and slot.
    pub fn state_file(&self, rom_stem: &str, slot: u8) -> PathBuf {
        self.states_dir()
            .join(format!("{}.{}.state", sanitize_file_stem(rom_stem), slot))
    }

    /// Path of `recent.toml` (recently played games).
    pub fn recent_file(&self) -> PathBuf {
        self.root.join("recent.toml")
    }

    /// Folder for recent-game thumbnails.
    pub fn thumbs_dir(&self) -> PathBuf {
        self.root.join("thumbs")
    }

    /// Folder for input replays.
    pub fn replays_dir(&self) -> PathBuf {
        self.root.join("replays")
    }

    /// Replay path for a ROM stem, made unique by a Unix timestamp in seconds.
    pub fn replay_file(&self, rom_stem: &str, unix_secs: u64) -> PathBuf {
        self.replays_dir()
            .join(format!("{}-{unix_secs}.rpl", sanitize_file_stem(rom_stem)))
    }
}

/// Makes a name safe to use as a Windows file stem.
pub fn sanitize_file_stem(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(MAX_STEM_CHARS)
        .collect();
    let trimmed = replaced.trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        return "untitled".to_string();
    }
    let upper = trimmed.to_ascii_uppercase();
    let base = upper.split('.').next().unwrap_or("").trim_end();
    if RESERVED_NAMES.contains(&base) {
        format!("_{trimmed}")
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join("ninrust-tests")
            .join(format!("{name}-{}", std::process::id()))
    }

    #[test]
    fn getters_follow_root() {
        let p = AppPaths::with_root("R");
        assert_eq!(p.root(), Path::new("R"));
        assert_eq!(p.config_file(), Path::new("R").join("config.toml"));
        assert_eq!(p.saves_dir(), Path::new("R").join("saves"));
        assert_eq!(p.states_dir(), Path::new("R").join("states"));
        assert_eq!(p.logs_dir(), Path::new("R").join("logs"));
    }

    #[test]
    fn saves_override() {
        let mut p = AppPaths::with_root("R");
        p.set_saves_dir(PathBuf::from("X"));
        assert_eq!(p.battery_file("a"), Path::new("X").join("a.sav"));
    }

    #[test]
    fn file_names_are_sanitized() {
        let p = AppPaths::with_root("R");
        assert_eq!(
            p.battery_file("Pokemon: Red/Blue"),
            Path::new("R").join("saves").join("Pokemon_ Red_Blue.sav")
        );
        assert_eq!(
            p.state_file("game", 2),
            Path::new("R").join("states").join("game.2.state")
        );
    }

    #[test]
    fn sanitize_edge_cases() {
        assert_eq!(sanitize_file_stem("CON"), "_CON");
        assert_eq!(sanitize_file_stem("lpt1"), "_lpt1");
        assert_eq!(sanitize_file_stem(""), "untitled");
        assert_eq!(sanitize_file_stem("..  "), "untitled");
        assert_eq!(sanitize_file_stem("name. "), "name");
        assert_eq!(sanitize_file_stem(&"é".repeat(300)).chars().count(), 120);
    }

    #[test]
    fn from_env_computes_a_path() {
        assert!(AppPaths::from_env().is_ok());
    }

    #[test]
    fn ensure_dirs_creates_folders() {
        let root = temp_root("paths");
        let p = AppPaths::with_root(&root);
        p.ensure_dirs().unwrap();
        for d in ["saves", "states", "logs"] {
            assert!(root.join(d).is_dir());
        }
    }
}
