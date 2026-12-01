use std::path::PathBuf;

use ninrust_core::SystemKind;

use super::*;
use crate::storage::paths::AppPaths;

fn temp_paths(name: &str) -> AppPaths {
    let root = std::env::temp_dir()
        .join("ninrust-tests")
        .join(format!("recent-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    AppPaths::with_root(root)
}

fn entry(n: u32) -> RecentEntry {
    RecentEntry {
        path: PathBuf::from(format!("roms/game{n}.nes")),
        system: SystemKind::Nes,
        title: format!("Game {n}"),
        last_played: u64::from(n),
        crc32: n,
    }
}

#[test]
fn order_and_cap() {
    let mut l = RecentList::new();
    for n in 0..10 {
        l.touch(entry(n));
    }
    assert_eq!(l.entries().len(), MAX_RECENT);
    assert_eq!(l.entries()[0].crc32, 9);
    assert_eq!(l.entries()[7].crc32, 2);
}

#[test]
fn touch_dedupes_and_moves_to_front() {
    let mut l = RecentList::new();
    l.touch(entry(1));
    l.touch(entry(2));
    let mut again = entry(1);
    again.title = "Renamed".to_string();
    l.touch(again);
    assert_eq!(l.entries().len(), 2);
    assert_eq!(l.entries()[0].title, "Renamed");
    if cfg!(windows) {
        let mut upper = entry(2);
        upper.path = PathBuf::from("ROMS/GAME2.NES");
        l.touch(upper);
        assert_eq!(l.entries().len(), 2);
    }
}

#[test]
fn remove_entry() {
    let mut l = RecentList::new();
    l.touch(entry(1));
    l.touch(entry(2));
    l.remove(&entry(1).path);
    assert_eq!(l.entries().len(), 1);
    assert_eq!(l.entries()[0].crc32, 2);
}

#[test]
fn save_and_load_roundtrip() {
    let paths = temp_paths("roundtrip");
    let mut l = RecentList::new();
    l.touch(entry(1));
    let mut e = entry(2);
    e.system = SystemKind::MegaDrive;
    l.touch(e);
    l.save(&paths).unwrap();
    assert_eq!(RecentList::load(&paths), l);
    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn missing_or_corrupt_file_gives_empty_list() {
    let paths = temp_paths("corrupt");
    assert!(RecentList::load(&paths).entries().is_empty());
    std::fs::create_dir_all(paths.root()).unwrap();
    std::fs::write(paths.recent_file(), b"games = [[[ not toml \xff").unwrap();
    assert!(RecentList::load(&paths).entries().is_empty());
    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn exists_checks_the_file() {
    let paths = temp_paths("exists");
    std::fs::create_dir_all(paths.root()).unwrap();
    let file = paths.root().join("a.nes");
    std::fs::write(&file, b"x").unwrap();
    let mut e = entry(1);
    e.path = file.clone();
    assert!(exists(&e));
    std::fs::remove_file(&file).unwrap();
    assert!(!exists(&e));
    let _ = std::fs::remove_dir_all(paths.root());
}
