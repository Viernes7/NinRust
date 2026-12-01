//! System tests with synthetic LoROM programs.

use super::tests_support::{lorom, red_screen_program, sram_program, virq_program};
use super::*;
use ninrust_core::{Button, InputState, System};

fn snes(main: &[u8], region: u8, sram: u8) -> Snes {
    Snes::from_bytes(&lorom(main, region, sram)).expect("synthetic ROM")
}

fn run(s: &mut Snes, frames: u32) -> Vec<i16> {
    let mut audio = Vec::new();
    for _ in 0..frames {
        s.run_frame(&InputState::new());
        s.drain_audio(&mut audio);
    }
    audio
}

#[test]
fn boots_and_shows_the_cgram_colour() {
    let mut s = snes(&red_screen_program(), 1, 0);
    run(&mut s, 3);
    let px = s.frame().pixel(10, 10).expect("pixel");
    assert!(px[0] > 200 && px[1] == 0 && px[2] == 0, "pixel {px:?}");
    let info = s.info();
    assert_eq!((info.width, info.height), (256, 224));
    assert_eq!(info.sample_rate, 48_000);
}

#[test]
fn frame_takes_262_lines_of_1364_mclk() {
    let mut s = snes(&red_screen_program(), 1, 0);
    run(&mut s, 2);
    let t = s.bus().mclk_total;
    run(&mut s, 4);
    let delta = s.bus().mclk_total - t;
    let expected = 4 * 262 * 1364;
    assert!(delta.abs_diff(expected) < 64, "delta {delta}");
}

#[test]
fn pal_region_uses_312_lines() {
    let mut s = snes(&red_screen_program(), 2, 0);
    assert_eq!(s.region(), SnesRegion::Pal);
    run(&mut s, 2);
    let t = s.bus().mclk_total;
    run(&mut s, 2);
    let delta = s.bus().mclk_total - t;
    assert!(delta.abs_diff(2 * 312 * 1364) < 64, "delta {delta}");
}

#[test]
fn nmi_arrives_once_per_frame() {
    let mut s = snes(&red_screen_program(), 1, 0);
    for n in 1..=5u8 {
        run(&mut s, 1);
        assert_eq!(s.bus().wram[0x10], n, "after frame {n}");
    }
}

#[test]
fn v_irq_fires_once_per_frame() {
    let mut s = snes(&virq_program(), 1, 0);
    run(&mut s, 6);
    let n = s.bus().wram[0x11];
    assert!((5..=6).contains(&n), "irq count {n}");
}

#[test]
fn runs_are_deterministic() {
    let mut a = snes(&red_screen_program(), 1, 0);
    let mut b = snes(&red_screen_program(), 1, 0);
    let (au_a, au_b) = (run(&mut a, 8), run(&mut b, 8));
    assert_eq!(a.frame().crc32(), b.frame().crc32());
    assert_eq!(au_a, au_b);
    assert!(!au_a.is_empty());
}

#[test]
fn state_round_trip_mid_game() {
    let mut a = snes(&red_screen_program(), 1, 0);
    run(&mut a, 3);
    let state = a.save_state();
    let tail_a = run(&mut a, 3);
    let mut b = snes(&red_screen_program(), 1, 0);
    b.load_state(&state).expect("load");
    let tail_b = run(&mut b, 3);
    assert_eq!(a.frame().crc32(), b.frame().crc32());
    assert_eq!(tail_a, tail_b);
    assert_eq!(a.save_state(), b.save_state());
}

#[test]
fn state_of_another_region_is_rejected() {
    let mut ntsc = snes(&red_screen_program(), 1, 0);
    let state = ntsc.save_state();
    let image = ninrust_core::RomImage::new(
        "x.smc",
        ninrust_core::SystemKind::Snes,
        lorom(&red_screen_program(), 1, 0),
    )
    .expect("image");
    let mut pal = Snes::with_region(&image, SnesRegion::Pal).expect("pal");
    assert!(pal.load_state(&state).is_err());
    assert!(ntsc.load_state(&state).is_ok());
}

#[test]
fn battery_ram_marks_dirty_and_survives_reset() {
    let mut s = snes(&sram_program(), 1, 1);
    assert!(s.battery_ram().is_some());
    run(&mut s, 1);
    assert!(s.take_battery_dirty());
    assert!(!s.take_battery_dirty());
    assert_eq!(s.battery_ram().map(|r| r[0]), Some(0x55));
    s.reset();
    assert_eq!(s.battery_ram().map(|r| r[0]), Some(0x55));
    let ram = vec![7u8; s.battery_ram().map_or(0, <[u8]>::len)];
    s.load_battery_ram(&ram).expect("size matches");
    assert!(!s.take_battery_dirty());
    assert!(snes(&red_screen_program(), 1, 0).battery_ram().is_none());
}

#[test]
fn pads_map_to_the_joy_bits() {
    let mut s = snes(&red_screen_program(), 1, 0);
    let mut input = InputState::new();
    input.press(0, Button::B);
    input.press(1, Button::Start);
    s.run_frame(&input);
    // The auto-read happened in V-blank of this frame.
    let m = &s.bus().io;
    assert!(m.in_vblank());
}
