//! Persistent list of the most recently played games.

use std::path::{Path, PathBuf};

use ninrust_core::SystemKind;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::logging;
use crate::storage::atomic::{read_optional, write_atomic};
use crate::storage::paths::AppPaths;

/// Maximum number of remembered games.
pub const MAX_RECENT: usize = 8;

/// One recently played game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentEntry {
    /// Path of the ROM file.
    pub path: PathBuf,
    /// System the ROM runs on.
    pub system: SystemKind,
    /// Display title.
    pub title: String,
    /// Last play time, in Unix seconds.
    pub last_played: u64,
    /// CRC32 of the ROM (also names the thumbnail).
    pub crc32: u32,
}

#[derive(Serialize, Deserialize)]
struct RawEntry {
    path: String,
    system: String,
    title: String,
    last_played: u64,
    crc32: u32,
}

#[derive(Serialize, Deserialize, Default)]
struct RawFile {
    #[serde(default)]
    games: Vec<RawEntry>,
}

fn system_id(kind: SystemKind) -> &'static str {
    match kind {
        SystemKind::GameBoy => "gb",
        SystemKind::GameBoyColor => "gbc",
        SystemKind::Nes => "nes",
        SystemKind::GameBoyAdvance => "gba",
        SystemKind::MegaDrive => "md",
        SystemKind::Snes => "snes",
    }
}

fn system_from_id(id: &str) -> Option<SystemKind> {
    SystemKind::ALL.into_iter().find(|k| system_id(*k) == id)
}

fn path_key(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.into_owned()
    }
}

/// Whether the ROM file of an entry still exists. Never deletes anything.
pub fn exists(entry: &RecentEntry) -> bool {
    entry.path.is_file()
}

/// Most-recent-first list of at most [`MAX_RECENT`] games.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentList {
    entries: Vec<RecentEntry>,
}

impl RecentList {
    /// Creates an empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the list; a missing or corrupt file gives an empty list.
    pub fn load(paths: &AppPaths) -> Self {
        let file = paths.recent_file();
        let data = match read_optional(&file) {
            Ok(Some(d)) => d,
            Ok(None) => return Self::new(),
            Err(e) => {
                logging::warn(&format!("Cannot read the recent games list: {e}"));
                return Self::new();
            }
        };
        let parsed = std::str::from_utf8(&data)
            .map_err(|e| e.to_string())
            .and_then(|t| toml::from_str::<RawFile>(t).map_err(|e| e.to_string()));
        match parsed {
            Ok(raw) => Self::from_raw(raw),
            Err(e) => {
                logging::warn(&format!(
                    "The recent games list is corrupt, ignoring it: {e}"
                ));
                Self::new()
            }
        }
    }

    fn from_raw(raw: RawFile) -> Self {
        let mut list = Self::new();
        for r in raw.games {
            let Some(system) = system_from_id(&r.system) else {
                continue;
            };
            let entry = RecentEntry {
                path: PathBuf::from(r.path),
                system,
                title: r.title,
                last_played: r.last_played,
                crc32: r.crc32,
            };
            let key = path_key(&entry.path);
            if list.entries.iter().all(|e| path_key(&e.path) != key) {
                list.entries.push(entry);
            }
        }
        list.entries.truncate(MAX_RECENT);
        list
    }

    /// Writes the list atomically.
    pub fn save(&self, paths: &AppPaths) -> AppResult<()> {
        let raw = RawFile {
            games: self
                .entries
                .iter()
                .map(|e| RawEntry {
                    path: e.path.to_string_lossy().into_owned(),
                    system: system_id(e.system).to_string(),
                    title: e.title.clone(),
                    last_played: e.last_played,
                    crc32: e.crc32,
                })
                .collect(),
        };
        let text = toml::to_string(&raw).map_err(|e| AppError::Config(e.to_string()))?;
        write_atomic(&paths.recent_file(), text.as_bytes())
    }

    /// Moves or inserts an entry at the front, replacing any same-path one.
    pub fn touch(&mut self, entry: RecentEntry) {
        let key = path_key(&entry.path);
        self.entries.retain(|e| path_key(&e.path) != key);
        self.entries.insert(0, entry);
        self.entries.truncate(MAX_RECENT);
    }

    /// Removes the entry with this path (the file itself is untouched).
    pub fn remove(&mut self, path: &Path) {
        let key = path_key(path);
        self.entries.retain(|e| path_key(&e.path) != key);
    }

    /// Entries, most recent first.
    pub fn entries(&self) -> &[RecentEntry] {
        &self.entries
    }
}
