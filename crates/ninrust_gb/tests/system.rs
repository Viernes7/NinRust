//! `System` API tests for the Game Boy core on a synthetic ROM.

use ninrust_core::{CoreError, InputState, RomImage, System, SystemKind, decode_state};
use ninrust_gb::{GameBoy, Model};

/// Builds a 32 KiB ROM with a valid header whose code is an infinite `JR -2` loop.
fn synthetic_rom(cgb: u8, cart_type: u8) -> Vec<u8> {
    let mut d = vec![0u8; 0x8000];
    d[0x100..0x102].copy_from_slice(&[0x18, 0xFE]);
    d[0x134..0x13A].copy_from_slice(b"SYSTST");
    d[0x143] = cgb;
    d[0x147] = cart_type;
    d[0x149] = if cart_type == 0x03 { 2 } else { 0 };
    d[0x14D] = d[0x134..=0x14C]
        .iter()
        .fold(0u8, |x, &b| x.wrapping_sub(b).wrapping_sub(1));
    d
}

fn machine() -> GameBoy {
    GameBoy::new_with_rom_bytes("synthetic", &synthetic_rom(0, 0)).expect("valid rom")
}

fn run(gb: &mut GameBoy, frames: u32) -> (u32, Vec<i16>) {
    let input = InputState::new();
    let mut audio = Vec::new();
    for _ in 0..frames {
        gb.run_frame(&input);
    }
    gb.drain_audio(&mut audio);
    (gb.frame().crc32(), audio)
}

#[test]
fn info_and_audio_rate() {
    let mut gb = machine();
    let info = gb.info();
    assert_eq!(
        (info.width, info.height, info.sample_rate),
        (160, 144, 48_000)
    );
    assert!((info.frame_rate - 59.7275).abs() < 0.001);
    // The first frame is partial (power-on state is mid-frame); align to a frame edge.
    run(&mut gb, 1);
    let (_, audio) = run(&mut gb, 60);
    let stereo_frames = i64::try_from(audio.len() / 2).expect("fits");
    let expected = 48_000_f64 * 60.0 / info.frame_rate;
    assert!(audio.len() % 2 == 0);
    assert!(
        (stereo_frames - expected as i64).abs() <= 2,
        "got {stereo_frames}, expected about {expected}"
    );
}

#[test]
fn save_and_load_replay_identically() {
    let mut gb = machine();
    run(&mut gb, 10);
    let state = gb.save_state();
    let first = run(&mut gb, 30);
    gb.load_state(&state).expect("state loads");
    let second = run(&mut gb, 30);
    assert_eq!(first, second);
}

#[test]
fn state_of_another_rom_is_rejected() {
    let mut other_rom = synthetic_rom(0, 0);
    other_rom[0x200] = 0x42;
    let other = GameBoy::new_with_rom_bytes("other", &other_rom).expect("valid rom");
    let mut gb = machine();
    let result = gb.load_state(&other.save_state());
    assert!(matches!(result, Err(CoreError::StateMismatch(_))));
}

#[test]
fn garbage_state_fails_and_game_keeps_running() {
    let mut gb = machine();
    run(&mut gb, 5);
    let good = gb.save_state();
    assert!(gb.load_state(&[1, 2, 3, 4, 5]).is_err());
    let mut truncated = good.clone();
    truncated.truncate(good.len() / 2);
    assert!(gb.load_state(&truncated).is_err());
    assert_eq!(
        gb.save_state(),
        good,
        "failed loads must not alter the machine"
    );
    run(&mut gb, 2);
}

#[test]
fn color_cartridges() {
    for flag in [0xC0u8, 0x80] {
        let image =
            RomImage::new("cgb", SystemKind::GameBoyColor, synthetic_rom(flag, 0)).expect("image");
        let gb = GameBoy::new(&image).expect("color cartridge runs");
        assert_eq!(gb.info().kind, SystemKind::GameBoyColor);
        assert_eq!(gb.model(), Model::Cgb);
    }
    let dmg = machine();
    assert_eq!(dmg.info().kind, SystemKind::GameBoy);
    assert_eq!(dmg.model(), Model::Dmg);
    let nes = RomImage::new("nes", SystemKind::Nes, synthetic_rom(0, 0)).expect("image");
    assert!(GameBoy::new(&nes).is_err());
}

fn cgb_machine() -> GameBoy {
    GameBoy::new_with_rom_bytes("synthetic-cgb", &synthetic_rom(0xC0, 0)).expect("valid rom")
}

#[test]
fn cgb_save_and_load_replay_identically() {
    let mut gb = cgb_machine();
    run(&mut gb, 10);
    let state = gb.save_state();
    let first = run(&mut gb, 30);
    gb.load_state(&state).expect("state loads");
    let second = run(&mut gb, 30);
    assert_eq!(first, second);
}

#[test]
fn state_versions_follow_the_model() {
    let dmg = machine();
    let cgb = cgb_machine();
    let dmg_state = dmg.save_state();
    let cgb_state = cgb.save_state();
    let (h, _) = decode_state(&dmg_state, SystemKind::GameBoy, dmg_crc()).expect("dmg header");
    assert_eq!(h.version, 1);
    let (h, _) = decode_state(&cgb_state, SystemKind::GameBoyColor, cgb_crc()).expect("cgb header");
    assert_eq!(h.version, 2);
}

fn dmg_crc() -> u32 {
    RomImage::new("d", SystemKind::GameBoy, synthetic_rom(0, 0))
        .expect("image")
        .crc32()
}

fn cgb_crc() -> u32 {
    RomImage::new("c", SystemKind::GameBoyColor, synthetic_rom(0xC0, 0))
        .expect("image")
        .crc32()
}

#[test]
fn reset_keeps_battery_ram() {
    let mut gb = GameBoy::new_with_rom_bytes("save", &synthetic_rom(0, 0x03)).expect("rom");
    let ram = vec![0xAB; 8 * 1024];
    gb.load_battery_ram(&ram).expect("ram loads");
    run(&mut gb, 3);
    gb.reset();
    assert_eq!(gb.battery_ram(), Some(ram.as_slice()));
}

#[test]
#[ignore]
fn cpu_instrs_through_system_api() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test_roms/gb/cpu_instrs.gb"
    );
    let Ok(bytes) = std::fs::read(path) else {
        println!("Skipping: ROM not found at {path}");
        return;
    };
    let mut gb = GameBoy::new_with_rom_bytes("cpu_instrs", &bytes).expect("valid rom");
    let input = InputState::new();
    let mut text = String::new();
    let mut serial = Vec::new();
    for _ in 0..4000 {
        gb.run_frame(&input);
        gb.drain_serial(&mut serial);
        text.push_str(&String::from_utf8_lossy(&serial));
        serial.clear();
        if text.contains("Passed") || text.contains("Failed") {
            break;
        }
    }
    println!("{text}");
    assert!(text.contains("Passed"), "cpu_instrs did not pass:\n{text}");
}
