//! Tests of the `[input.gameboy]` migration and atomic saving.

use super::*;

#[test]
fn gameboy_table_migrates_to_gb_and_gbc() {
    let c = parse_config("[input.gameboy]\na = \"Q\"\nstart = \"Space\"\n").unwrap();
    for sys in [KeySystem::Gb, KeySystem::Gbc] {
        assert_eq!(c.keys(sys, 0).get("a"), Some("Q"));
        assert_eq!(c.keys(sys, 0).get("start"), Some("Space"));
    }
    assert_eq!(c.keys(KeySystem::Nes, 0).get("a"), Some("X"));
    assert_eq!(c.keys(KeySystem::Gba, 0).get("a"), Some("X"));
    assert_eq!(c.keys(KeySystem::Gb, 0).get("up"), Some("ArrowUp"));
    let text = toml::to_string_pretty(&c).unwrap();
    assert!(!text.contains("gameboy"));
}

#[test]
fn existing_new_table_wins() {
    let c = parse_config("[input.gameboy]\na = \"Q\"\n[input.gb]\na = \"W\"\n").unwrap();
    assert_eq!(c.keys(KeySystem::Gb, 0).get("a"), Some("W"));
    assert_eq!(c.keys(KeySystem::Gbc, 0).get("a"), Some("Q"));
}

#[test]
fn save_now_writes_atomically() {
    let dir = std::env::temp_dir()
        .join("ninrust-tests")
        .join(format!("savenow-{}", std::process::id()));
    let path = dir.join("config.toml");
    let mut c = Config::default();
    c.net.udp_port = 5000;
    save_config(&path, &c).unwrap();
    assert!(!dir.join("config.toml.tmp").exists());
    assert_eq!(load_or_create(&path).unwrap().config, c);
    let _ = std::fs::remove_dir_all(&dir);
}
