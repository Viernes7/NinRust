//! Save state round trips on real ROMs (ignored) and battery RAM on a synthetic ROM.

use ninrust_core::{InputState, System};
use ninrust_gb::GameBoy;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test_roms/gb/");

fn load(name: &str) -> Option<GameBoy> {
    let rom = std::fs::read(format!("{DIR}{name}")).ok()?;
    GameBoy::new_with_rom_bytes(name, &rom).ok()
}

fn run(gb: &mut GameBoy, frames: u32) -> (u32, Vec<i16>) {
    let input = InputState::new();
    let mut audio = Vec::new();
    for _ in 0..frames {
        gb.run_frame(&input);
        gb.drain_audio(&mut audio);
    }
    (gb.frame().crc32(), audio)
}

#[test]
#[ignore]
fn state_round_trip_is_identical() {
    for name in ["dmg-acid2.gb", "cpu_instrs.gb"] {
        let (Some(mut a), Some(mut b)) = (load(name), load(name)) else {
            println!("Skipping: {name} not found in {DIR}");
            continue;
        };
        run(&mut a, 300);
        let state = a.save_state();
        let expected = run(&mut a, 300);
        b.load_state(&state).expect("state loads");
        let actual = run(&mut b, 300);
        assert_eq!(expected.0, actual.0, "{name}: frame differs");
        assert!(expected.1 == actual.1, "{name}: audio differs");
    }
}

#[test]
#[ignore]
fn state_from_other_rom_is_rejected() {
    let (Some(mut acid), Some(mut cpu)) = (load("dmg-acid2.gb"), load("cpu_instrs.gb")) else {
        println!("Skipping: ROMs not found in {DIR}");
        return;
    };
    run(&mut acid, 10);
    assert!(cpu.load_state(&acid.save_state()).is_err());
}

#[test]
#[ignore]
fn fresh_states_are_identical() {
    let (Some(a), Some(b)) = (load("dmg-acid2.gb"), load("dmg-acid2.gb")) else {
        println!("Skipping: dmg-acid2.gb not found in {DIR}");
        return;
    };
    assert!(a.save_state() == b.save_state());
}

/// 32 KiB MBC1+RAM+BATTERY ROM (8 KiB RAM) whose code writes to external RAM.
fn battery_rom() -> Vec<u8> {
    let mut d = vec![0u8; 0x8000];
    let code = [
        0x3E, 0x0A, // LD A,0x0A
        0xEA, 0x00, 0x00, // LD (0x0000),A : enable RAM
        0xEA, 0x00, 0xA0, // LD (0xA000),A
        0x18, 0xFE, // JR -2
    ];
    d[0x100..0x100 + code.len()].copy_from_slice(&code);
    d[0x134..0x13A].copy_from_slice(b"BATTST");
    d[0x147] = 0x03;
    d[0x149] = 0x02;
    d[0x14D] = d[0x134..=0x14C]
        .iter()
        .fold(0u8, |x, &b| x.wrapping_sub(b).wrapping_sub(1));
    d
}

#[test]
fn battery_ram_dirty_tracking() {
    let mut gb = GameBoy::new_with_rom_bytes("battery", &battery_rom()).expect("valid rom");
    assert_eq!(gb.battery_ram().map(<[u8]>::len), Some(8192));
    assert!(!gb.take_battery_dirty());
    gb.load_battery_ram(&[0u8; 8192]).expect("load ram");
    assert!(!gb.take_battery_dirty());
    run(&mut gb, 1);
    assert!(gb.take_battery_dirty());
    assert!(!gb.take_battery_dirty());
    assert_eq!(gb.battery_ram().map(|r| r[0]), Some(0x0A));
}
