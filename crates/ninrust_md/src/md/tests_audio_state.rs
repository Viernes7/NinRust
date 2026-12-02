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

/// Loads `state` into a fresh core and checks that both cores then stay identical.
fn assert_round_trip(state: &[u8], label: &str) -> MegaDrive {
    let mut b = MegaDrive::from_bytes(&idle_rom()).unwrap();
    if let Err(e) = b.load_state(state) {
        panic!("{label}: the state does not load: {e}");
    }
    assert_eq!(b.save_state(), state, "{label}: save/load/save differs");
    b
}

#[test]
fn state_saved_without_draining_audio_loads() {
    let mut md = MegaDrive::from_bytes(&idle_rom()).unwrap();
    make_noise(&mut md);
    let input = InputState::new();
    // Nobody drains: the queues would hold well over 65536 frames without a cap.
    for frames in [1u32, 2, 40, 100, 300] {
        for _ in 0..frames {
            md.run_frame(&input);
        }
        let state = md.save_state();
        let mut b = assert_round_trip(&state, "undrained");
        let mut c = assert_round_trip(&state, "undrained twice");
        assert_eq!(run(&mut c, 3), run(&mut b, 3));
    }
}

#[test]
fn state_saved_mid_audio_frame_loads() {
    let mut md = MegaDrive::from_bytes(&idle_rom()).unwrap();
    make_noise(&mut md);
    for _ in 0..4 {
        // A few scanlines of a frame, then drain only part of the audio.
        for _ in 0..37 {
            md.run_line();
        }
        let mut out = Vec::new();
        md.drain_audio(&mut out);
        for _ in 0..61 {
            md.run_line();
        }
        assert_round_trip(&md.save_state(), "mid frame");
    }
}

#[test]
fn faster_stream_backlog_stays_bounded_and_loads() {
    let mut md = MegaDrive::from_bytes(&idle_rom()).unwrap();
    make_noise(&mut md);
    // Only the PSG delivers samples for a long time: its surplus must not pile up.
    let psg = vec![1000i32; 2 * 20_000];
    for _ in 0..50 {
        md.bus_mut().mixer.push_psg(&psg);
        let mut out = Vec::new();
        md.drain_audio(&mut out);
    }
    let state = md.save_state();
    assert!(state.len() < 400_000, "state grew to {} bytes", state.len());
    assert_round_trip(&state, "psg backlog");
}

/// Builds a version 4 state whose mixer block carries a long `psg_out` backlog,
/// like the ones written before the backlog was bounded.
fn legacy_state_with_backlog(md: &MegaDrive, backlog: usize) -> Vec<u8> {
    let state = md.save_state();
    let (_, payload) = decode_state(&state, SystemKind::MegaDrive, md.rom_crc32()).unwrap();
    let mut mixer = ninrust_core::state_format::StateWriter::new();
    md.bus().mixer.save_state(&mut mixer);
    let tail = mixer.into_bytes().len();
    let mut w = ninrust_core::state_format::StateWriter::new();
    for _ in 0..2 {
        w.write_u64(0); // phase
        w.write_bool(true); // active
        w.write_u32(0); // empty input queue
    }
    w.write_u64(0);
    w.write_u64(0); // filter
    w.write_u32(0); // ym_out
    w.write_u32(backlog as u32);
    for i in 0..backlog {
        w.write_i32(i as i32);
        w.write_i32(-(i as i32));
    }
    let mut body = payload[..payload.len() - tail].to_vec();
    body.extend_from_slice(&w.into_bytes());
    encode_state(4, SystemKind::MegaDrive, md.rom_crc32(), &body)
}

#[test]
fn state_with_long_backlog_still_loads() {
    let mut md = MegaDrive::from_bytes(&idle_rom()).unwrap();
    make_noise(&mut md);
    run(&mut md, 3);
    let old = legacy_state_with_backlog(&md, 125_773);
    md.load_state(&old).unwrap();
    // It loads and is saved back in bounded form that loads again.
    assert_round_trip(&md.save_state(), "after legacy backlog");
}

#[test]
fn state_with_truncated_audio_block_is_rejected() {
    let mut md = MegaDrive::from_bytes(&idle_rom()).unwrap();
    make_noise(&mut md);
    run(&mut md, 3);
    let state = md.save_state();
    let (_, payload) = decode_state(&state, SystemKind::MegaDrive, md.rom_crc32()).unwrap();
    // Cut the block in the middle of the last list: the length no longer fits the data.
    let cut = encode_state(
        4,
        SystemKind::MegaDrive,
        md.rom_crc32(),
        &payload[..payload.len() - 3],
    );
    assert!(md.load_state(&cut).is_err());
}

const BOMBERMAN: &str = r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\sega (genesis.gen)\Mega Bomberman (USA).zip";
const BOMBERMAN_STATE: &str =
    r"C:\Users\Usuario\AppData\Roaming\NinRust\states\Mega Bomberman (USA).0.state";

/// Extracts the first entry of a zip archive (stored or deflated).
fn unzip_first(bytes: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let u16le = |o: usize| usize::from(u16::from_le_bytes([bytes[o], bytes[o + 1]]));
    let u32le = |o: usize| {
        u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]) as usize
    };
    let eocd = (0..=bytes.len() - 22)
        .rev()
        .find(|&i| bytes[i..i + 4] == [0x50, 0x4B, 5, 6])
        .unwrap();
    let cd = u32le(eocd + 16);
    let (method, size, local) = (u16le(cd + 10), u32le(cd + 20), u32le(cd + 42));
    let start = local + 30 + u16le(local + 26) + u16le(local + 28);
    let data = &bytes[start..start + size];
    if method == 0 {
        return data.to_vec();
    }
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(data)
        .read_to_end(&mut out)
        .unwrap();
    out
}

/// Mega Bomberman (the user's ROM): states saved with and without draining load back.
#[test]
#[ignore = "needs the user's Mega Bomberman ROM"]
fn user_mega_bomberman_state_round_trips() {
    let Ok(zip) = std::fs::read(BOMBERMAN) else {
        eprintln!("Mega Bomberman missing, skipped");
        return;
    };
    let rom = unzip_first(&zip);
    for drain in [true, false] {
        let mut md = MegaDrive::from_bytes(&rom).unwrap();
        let mut audio = Vec::new();
        for f in 0..900u32 {
            let mut input = InputState::new();
            if f % 60 < 4 {
                input.press(0, ninrust_core::Button::Start);
            }
            md.run_frame(&input);
            if drain {
                audio.clear();
                md.drain_audio(&mut audio);
            }
            if [0, 6, 119, 299, 599, 899].contains(&f) {
                let state = md.save_state();
                let mut b = MegaDrive::from_bytes(&rom).unwrap();
                b.load_state(&state).unwrap_or_else(|e| {
                    panic!("drain={drain} frame {f}: {e}");
                });
                assert_eq!(b.save_state(), state, "drain={drain} frame {f}");
            }
        }
    }
}

/// The user's own version 4 state (written before the fix) must load (read only).
#[test]
#[ignore = "needs the user's Mega Bomberman ROM and state"]
fn user_mega_bomberman_saved_state_loads() {
    let (Ok(zip), Ok(state)) = (std::fs::read(BOMBERMAN), std::fs::read(BOMBERMAN_STATE)) else {
        eprintln!("Mega Bomberman ROM or state missing, skipped");
        return;
    };
    let mut md = MegaDrive::from_bytes(&unzip_first(&zip)).unwrap();
    md.load_state(&state).unwrap();
    let again = md.save_state();
    let mut b = MegaDrive::from_bytes(&unzip_first(&zip)).unwrap();
    b.load_state(&again).unwrap();
    assert!(!run(&mut md, 30).is_empty());
}
