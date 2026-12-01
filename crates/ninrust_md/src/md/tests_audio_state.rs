//! Audio continuity across save states (mixer phase, filter and pending samples).

use super::*;
use ninrust_core::{InputState, System, decode_state, encode_state};

/// A ROM that just spins; the sound chips are driven from the test.
fn idle_rom() -> Vec<u8> {
    let mut rom = vec![0u8; 0x2_0000];
    rom[0..4].copy_from_slice(&0x00FF_FFF0u32.to_be_bytes());
    rom[4..8].copy_from_slice(&0x200u32.to_be_bytes());
    rom[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    rom[0x1F0] = b'U';
    rom[0x200..0x202].copy_from_slice(&[0x60, 0xFE]); // bra.s self
    rom
}

/// Starts a PSG tone and an FM channel DAC pattern so the mixer has real input.
fn make_noise(md: &mut MegaDrive) {
    let bus = md.bus_mut();
    for byte in [0x8A, 0x05, 0x90, 0xC5, 0xB0] {
        bus.psg.write(byte); // tone 0 (period 0x5A), tone 2 (period 5), full volume
    }
    bus.ym2612.write(0, 0x2B);
    bus.ym2612.write(1, 0x80); // DAC enabled
    bus.ym2612.write(0, 0x2A);
    bus.ym2612.write(1, 0xE0);
}

fn run(md: &mut MegaDrive, frames: u32) -> Vec<i16> {
    let input = InputState::new();
    let mut audio = Vec::new();
    for _ in 0..frames {
        md.run_frame(&input);
        md.drain_audio(&mut audio);
    }
    audio
}

#[test]
fn restored_core_produces_identical_audio() {
    let mut a = MegaDrive::from_bytes(&idle_rom()).unwrap();
    make_noise(&mut a);
    run(&mut a, 7);
    let state = a.save_state();
    let mut b = MegaDrive::from_bytes(&idle_rom()).unwrap();
    b.load_state(&state).unwrap();
    let (audio_a, audio_b) = (run(&mut a, 5), run(&mut b, 5));
    assert!(audio_a.iter().any(|&s| s != 0), "test needs audible audio");
    assert_eq!(audio_a, audio_b);
    assert_eq!(a.save_state(), b.save_state());
}

#[test]
fn state_version_3_loads_without_mixer_block() {
    let mut md = MegaDrive::from_bytes(&idle_rom()).unwrap();
    make_noise(&mut md);
    run(&mut md, 3);
    let state = md.save_state();
    let (_, payload) = decode_state(&state, SystemKind::MegaDrive, md.rom_crc32()).unwrap();
    let mut mixer = ninrust_core::state_format::StateWriter::new();
    md.bus().mixer.save_state(&mut mixer);
    let tail = mixer.into_bytes().len();
    let old = encode_state(
        3,
        SystemKind::MegaDrive,
        md.rom_crc32(),
        &payload[..payload.len() - tail],
    );
    md.load_state(&old).unwrap();
    // The mixer starts empty but the core keeps running.
    assert!(!run(&mut md, 2).is_empty());
}
