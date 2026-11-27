//! Whole-system tests on a synthetic NROM ROM.

use ninrust_core::{CoreError, InputState, RomImage, System, SystemKind};
use ninrust_nes::Nes;

/// Enables NMI and rendering, then spins; the NMI handler counts frames in $00.
fn rom() -> Vec<u8> {
    let mut rom = vec![0u8; 16];
    rom[..4].copy_from_slice(b"NES\x1A");
    rom[4] = 1;
    rom[5] = 1;
    let mut prg = vec![0xEAu8; 0x4000];
    let code = [
        0x78, 0xA2, 0xFF, 0x9A, 0xA9, 0x80, 0x8D, 0x00, 0x20, 0xA9, 0x1E, 0x8D, 0x01, 0x20, 0x4C,
        0x0E, 0x80,
    ];
    prg[..code.len()].copy_from_slice(&code);
    prg[0x20..0x23].copy_from_slice(&[0xE6, 0x00, 0x40]);
    prg[0x3FFA..0x3FFC].copy_from_slice(&0x8020u16.to_le_bytes());
    prg[0x3FFC..0x3FFE].copy_from_slice(&0x8000u16.to_le_bytes());
    rom.extend(prg);
    rom.extend(vec![0x55u8; 0x2000]);
    rom
}

fn nes() -> Nes {
    Nes::new_with_rom_bytes("test.nes", &rom()).unwrap()
}

fn run(nes: &mut Nes, frames: usize) {
    let input = InputState::new();
    for _ in 0..frames {
        nes.run_frame(&input);
    }
}

#[test]
fn wrong_kind_is_rejected() {
    let image = RomImage::new("x.gb", SystemKind::GameBoy, rom()).unwrap();
    match Nes::new(&image) {
        Err(CoreError::UnsupportedCartridge(m)) => {
            assert_eq!(m, "Game Boy cartridges cannot run on a NES.")
        }
        _ => panic!("expected UnsupportedCartridge"),
    }
}

#[test]
fn info_values() {
    let info = nes().info();
    assert_eq!(info.kind, SystemKind::Nes);
    assert_eq!(
        (info.width, info.height, info.sample_rate),
        (256, 240, 48_000)
    );
    assert!((info.frame_rate - 60.0988).abs() < 0.001);
    assert_eq!(info.buttons.len(), 8);
}

#[test]
fn runs_deterministically_and_counts_frames() {
    let (mut a, mut b) = (nes(), nes());
    run(&mut a, 60);
    run(&mut b, 60);
    assert_eq!(a.frame().pixels(), b.frame().pixels());
    assert_eq!(a.save_state(), b.save_state());
    let count = a.peek(0);
    assert!((58..=60).contains(&count), "NMI count {count}");
    let mut audio = Vec::new();
    a.drain_audio(&mut audio);
    assert!(!audio.is_empty());
}

#[test]
fn save_load_round_trip() {
    let mut a = nes();
    run(&mut a, 10);
    let state = a.save_state();
    run(&mut a, 20);
    let mut b = nes();
    b.load_state(&state).unwrap();
    run(&mut b, 20);
    assert_eq!(a.save_state(), b.save_state());
    assert_eq!(a.frame().pixels(), b.frame().pixels());
}

#[test]
fn bad_state_is_rejected() {
    let mut a = nes();
    let mut state = a.save_state();
    assert!(a.load_state(&state[..10]).is_err());
    state.truncate(state.len() - 4);
    assert!(a.load_state(&state).is_err());
}

#[test]
fn reset_and_soft_reset() {
    let mut a = nes();
    run(&mut a, 10);
    assert!(a.peek(0) > 0);
    a.soft_reset();
    assert!(a.peek(0) > 0, "soft reset keeps RAM");
    a.reset();
    assert_eq!(a.peek(0), 0, "power cycle clears RAM");
    run(&mut a, 5);
    assert!(a.peek(0) > 0);
}

#[test]
fn nes_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<Nes>();
}
