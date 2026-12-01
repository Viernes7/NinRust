use super::messages::Messages;
use super::session::Session;
use super::start_card::relative_date;
use crate::config::Config;
use crate::storage::paths::AppPaths;

#[test]
fn relative_dates() {
    let day = 86_400;
    assert_eq!(relative_date(1000, 900), "Today");
    assert_eq!(relative_date(2 * day, day - 1), "Yesterday");
    assert_eq!(relative_date(10 * day, 7 * day), "3 days ago");
    assert_eq!(relative_date(5, 100), "Today");
}

fn temp_paths(tag: &str) -> AppPaths {
    let dir = std::env::temp_dir().join(format!("ninrust_start_{tag}_{}", std::process::id()));
    let paths = AppPaths::with_root(dir);
    let _ = paths.ensure_dirs();
    paths
}

fn find_rom() -> Option<std::path::PathBuf> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test_roms/nes");
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "nes"))
}

#[test]
fn session_registers_and_removes_recent() {
    let Some(rom) = find_rom() else { return };
    let paths = temp_paths("reg");
    let root = paths.root().to_path_buf();
    let mut msgs = Messages::new();
    let mut s = Session::new(paths, Config::default(), &mut msgs);
    assert!(!s.has_rom());
    assert!(s.open_rom(&rom, &mut msgs));
    assert_eq!(s.recent().entries().len(), 1);
    let reloaded = crate::recent::RecentList::load(&s.paths);
    assert_eq!(reloaded.entries().len(), 1);
    s.remove_recent(&rom, &mut msgs);
    assert!(s.recent().entries().is_empty());
    assert!(rom.is_file());
    s.shutdown();
    let _ = std::fs::remove_dir_all(root);
}
