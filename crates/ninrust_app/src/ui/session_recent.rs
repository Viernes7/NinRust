//! Recent-games bookkeeping of [`Session`]: index entries and thumbnails.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use ninrust_core::SystemKind;

use super::Session;
use crate::logging;
use crate::recent::{RecentEntry, RecentList, save_thumb};
use crate::ui::messages::Messages;

impl Session {
    /// Recently played games, most recent first.
    pub fn recent(&self) -> &RecentList {
        &self.recent
    }

    /// Forgets a recent game (the ROM file is untouched) and saves the list.
    pub fn remove_recent(&mut self, path: &Path, messages: &mut Messages) {
        self.recent.remove(path);
        if let Err(e) = self.recent.save(&self.paths) {
            messages.warn(e.to_string());
        }
    }

    /// Stores the last frame of the running game as its thumbnail.
    pub(super) fn save_current_thumb(&self) {
        let (Some(emu), true) = (&self.emu, self.rom_path.is_some()) else {
            return;
        };
        let crc = self.rom_crc32;
        let result = emu
            .with_frame(|f| save_thumb(&self.paths, crc, &f.frame))
            .transpose();
        if let Err(e) = result {
            logging::warn(&format!("Cannot save the thumbnail: {e}"));
        }
    }

    /// Puts the opened game first in the recent list and saves the list.
    pub(super) fn record_recent(
        &mut self,
        path: &Path,
        kind: SystemKind,
        title: &str,
        messages: &mut Messages,
    ) {
        let title = title.to_string();
        let last_played = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.recent.touch(RecentEntry {
            path: path.to_path_buf(),
            system: kind,
            title,
            last_played,
            crc32: self.rom_crc32,
        });
        if let Err(e) = self.recent.save(&self.paths) {
            messages.warn(e.to_string());
        }
    }
}
