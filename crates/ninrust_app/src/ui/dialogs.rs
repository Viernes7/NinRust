//! Native file dialogs.

use std::path::{Path, PathBuf};

use ninrust_core::SystemKind;

use crate::texts;

/// Extensions of every supported system plus `zip`.
pub fn all_extensions() -> Vec<String> {
    let mut all: Vec<String> = SystemKind::ALL
        .into_iter()
        .flat_map(|k| k.extensions().iter().map(|e| e.to_string()))
        .collect();
    all.push("zip".to_string());
    all
}

/// Shows a blocking "open ROM" dialog.
pub fn pick_rom(start_dir: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(texts::OPEN_ROM_TITLE)
        .add_filter("All supported", &all_extensions());
    for kind in SystemKind::ALL {
        dialog = dialog.add_filter(kind.display_name(), kind.extensions());
    }
    dialog = dialog.add_filter("All files", &["*"]);
    if let Some(dir) = start_dir.filter(|d| d.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_file()
}

/// Shows a blocking "open replay" dialog.
pub fn pick_replay(start_dir: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(texts::OPEN_REPLAY_TITLE)
        .add_filter("NinRust replay", &["rpl"]);
    if let Some(dir) = start_dir.filter(|d| d.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_list_covers_systems_and_zip() {
        let all = all_extensions();
        for e in ["gb", "gbc", "nes", "gba", "md", "smc", "sfc", "zip"] {
            assert!(all.iter().any(|x| x == e), "missing {e}");
        }
    }
}
