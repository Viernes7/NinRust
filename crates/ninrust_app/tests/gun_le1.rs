//! Lethal Enforcers 1 (Beta) replay: the game never enables the VDP HV latch
//! and averages two live HV reads in its level 2 handler, so the shot position
//! it stores must follow the pointer (ignored by default; skipped when the ROM
//! or the replay is missing).

use std::path::Path;

use ninrust_app::rom::load_rom;
use ninrust_core::System;
use ninrust_core::replay::Replay;
use ninrust_md::md::MegaDrive;

const ROM: &str = r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\sega (genesis.gen)\Lethal Enforcers (USA) (Beta) (1993-08-13).zip";
const RPL: &str = r"C:\Users\Usuario\AppData\Roaming\NinRust\replays\Lethal Enforcers (USA) (Beta) (1993-08-13)-1796090891.rpl";
/// Work RAM offsets of the game's shot x (2 * H) and y (line) bytes.
const SHOT_X: usize = 0xA07A;
const SHOT_Y: usize = 0xA07B;
/// (frame to read after, pointer x, pointer y) for each trigger press.
const SHOTS: [(usize, i32, i32); 4] = [
    (45, 139, 101),
    (61, 141, 78),
    (155, 44, 100),
    (262, 216, 64),
];

#[test]
#[ignore]
fn le1_shot_follows_the_pointer() {
    if !Path::new(ROM).exists() || !Path::new(RPL).exists() {
        eprintln!("skipped: ROM or replay missing");
        return;
    }
    let loaded = load_rom(Path::new(ROM)).expect("rom");
    let replay = Replay::decode(&std::fs::read(RPL).expect("rpl read")).expect("decode");
    let mut md = MegaDrive::new(&loaded.rom).expect("md");
    md.load_state(replay.start_state()).expect("load_state");
    for (i, input) in replay.frames().iter().enumerate() {
        md.run_frame(input);
        let mut audio = Vec::new();
        md.drain_audio(&mut audio);
        if let Some(&(_, px, py)) = SHOTS.iter().find(|s| s.0 == i) {
            let ram = &md.bus().work_ram;
            let (x, y) = (i32::from(ram[SHOT_X]), i32::from(ram[SHOT_Y]));
            let want_x = px * 4 / 5;
            assert!((x - want_x).abs() <= 3, "f{i}: x {x} vs {want_x}");
            assert!((y - py).abs() <= 2, "f{i}: y {y} vs {py}");
        }
    }
}
