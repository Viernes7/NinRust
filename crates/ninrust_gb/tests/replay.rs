//! Replay record/playback determinism on real ROMs (ignored: need test_roms).

use ninrust_core::{InputState, Replay, System};
use ninrust_gb::GameBoy;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test_roms/gb/");

fn load(name: &str) -> Option<GameBoy> {
    let rom = std::fs::read(format!("{DIR}{name}")).ok()?;
    GameBoy::new_with_rom_bytes(name, &rom).ok()
}

/// Bits of Up, Down, Left, Right, A, B, Select, Start.
const GB_BITS: [u16; 8] = [
    1 << 0,
    1 << 1,
    1 << 2,
    1 << 3,
    1 << 4,
    1 << 5,
    1 << 12,
    1 << 13,
];

fn pattern(n: u32) -> Vec<InputState> {
    let mut x: u32 = 0x1234_5678;
    (0..n)
        .map(|i| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let mut s = InputState::new();
            if i % 5 == 0 {
                let mask = GB_BITS
                    .iter()
                    .enumerate()
                    .fold(0u16, |m, (k, b)| if x >> k & 1 == 1 { m | b } else { m });
                s.set_mask(0, mask);
            }
            s
        })
        .collect()
}

fn play(gb: &mut GameBoy, inputs: &[InputState]) -> (u32, Vec<i16>) {
    let mut audio = Vec::new();
    for i in inputs {
        gb.run_frame(i);
        gb.drain_audio(&mut audio);
    }
    (gb.frame().crc32(), audio)
}

fn record(name: &str) -> Option<(Replay, (u32, Vec<i16>))> {
    let mut gb = load(name)?;
    play(&mut gb, &vec![InputState::new(); 120]);
    let mut replay = Replay::new(1, gb.save_state());
    let inputs = pattern(300);
    for i in &inputs {
        assert!(replay.push(*i));
    }
    Some((replay, play(&mut gb, &inputs)))
}

#[test]
#[ignore]
fn replay_reproduces_run() {
    for name in ["dmg-acid2.gb", "cpu_instrs.gb"] {
        let (Some((replay, expected)), Some(mut gb)) = (record(name), load(name)) else {
            println!("Skipping: {name} not found in {DIR}");
            continue;
        };
        let replay = Replay::decode(&replay.encode()).expect("decodes");
        gb.load_state(replay.start_state()).expect("start loads");
        let inputs: Vec<InputState> = (0..replay.len()).filter_map(|i| replay.frame(i)).collect();
        assert_eq!(inputs.len(), 300);
        let actual = play(&mut gb, &inputs);
        assert_eq!(expected.0, actual.0, "{name}: frame differs");
        assert!(expected.1 == actual.1, "{name}: audio differs");
    }
}

#[test]
#[ignore]
fn replay_from_other_rom_is_rejected() {
    let (Some((replay, _)), Some(mut cpu)) = (record("dmg-acid2.gb"), load("cpu_instrs.gb")) else {
        println!("Skipping: ROMs not found in {DIR}");
        return;
    };
    assert!(cpu.load_state(replay.start_state()).is_err());
}

#[test]
#[ignore]
fn write_sample_replay_for_cli() {
    let Some((replay, expected)) = record("dmg-acid2.gb") else {
        println!("Skipping: dmg-acid2.gb not found in {DIR}");
        return;
    };
    let dir = std::path::Path::new("C:/Users/Usuario/AppData/Local/Temp/ninrust-f4");
    std::fs::create_dir_all(dir).expect("scratch dir");
    std::fs::write(dir.join("acid2.nrr"), replay.encode()).expect("write");
    println!("expected frame_crc32={:08X}", expected.0);
}
