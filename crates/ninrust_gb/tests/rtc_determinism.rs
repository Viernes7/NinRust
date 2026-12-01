//! The MBC3 real-time clock must advance only by emulated cycles, never by the
//! wall clock: two instances started at different real times must stay equal.

use std::time::Duration;

use ninrust_core::{InputState, System};
use ninrust_gb::GameBoy;

/// 32 KiB MBC3+TIMER+RAM+BATTERY ROM whose code latches the clock and copies
/// the seconds register to work RAM, forever.
fn rtc_rom() -> Vec<u8> {
    let mut d = vec![0u8; 0x8000];
    let code = [
        0x3E, 0x0A, // LD A,0x0A
        0xEA, 0x00, 0x00, // LD (0x0000),A : enable RAM/RTC
        0x3E, 0x08, // LD A,0x08
        0xEA, 0x00, 0x40, // LD (0x4000),A : select the seconds register
        0xAF, // loop: XOR A
        0xEA, 0x00, 0x60, // LD (0x6000),A
        0x3C, // INC A
        0xEA, 0x00, 0x60, // LD (0x6000),A : latch
        0xFA, 0x00, 0xA0, // LD A,(0xA000)
        0xEA, 0x00, 0xC0, // LD (0xC000),A
        0x18, 0xF0, // JR loop
    ];
    d[0x100..0x100 + code.len()].copy_from_slice(&code);
    d[0x134..0x138].copy_from_slice(b"RTCT");
    d[0x147] = 0x10;
    d[0x149] = 0x02;
    d[0x14D] = d[0x134..=0x14C]
        .iter()
        .fold(0u8, |x, &b| x.wrapping_sub(b).wrapping_sub(1));
    d
}

fn run(gb: &mut GameBoy, frames: u32) {
    let input = InputState::new();
    let mut audio = Vec::new();
    for _ in 0..frames {
        gb.run_frame(&input);
        gb.drain_audio(&mut audio);
    }
}

#[test]
fn rtc_does_not_depend_on_wall_clock() {
    let rom = rtc_rom();
    let mut a = GameBoy::new_with_rom_bytes("rtc", &rom).expect("rom a");
    run(&mut a, 200);
    // Different real time before and while B runs.
    std::thread::sleep(Duration::from_millis(1500));
    let mut b = GameBoy::new_with_rom_bytes("rtc", &rom).expect("rom b");
    run(&mut b, 100);
    std::thread::sleep(Duration::from_millis(1500));
    run(&mut b, 100);
    assert!(a.save_state() == b.save_state(), "states differ");
}

#[test]
fn rtc_advances_with_cycles() {
    let rom = rtc_rom();
    let mut a = GameBoy::new_with_rom_bytes("rtc", &rom).expect("rom");
    run(&mut a, 10);
    let early = a.save_state();
    // About 3 emulated seconds (60 frames each) later the state must differ.
    run(&mut a, 190);
    assert!(a.save_state() != early);
    // A frozen core does not change when real time passes.
    let frozen = a.save_state();
    std::thread::sleep(Duration::from_millis(1100));
    assert!(a.save_state() == frozen);
}
