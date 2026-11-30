//! Runs the user's ROMs for 600 frames (ignored by default; skipped if absent).

use ninrust_core::{Button, InputState, System};
use ninrust_md::md::MegaDrive;

const DIR: &str = r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\sega (genesis.gen)";

#[test]
#[ignore]
fn user_roms_run_600_frames() {
    let Ok(entries) = std::fs::read_dir(DIR) else {
        eprintln!("ROM folder missing, skipped");
        return;
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "gen"))
        .collect();
    paths.sort();
    for path in paths {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let mut md = match MegaDrive::from_bytes(&bytes) {
            Ok(m) => m,
            Err(e) => {
                println!("{}: load error {e}", path.display());
                continue;
            }
        };
        let mut audio = Vec::new();
        for f in 0..600u32 {
            let mut input = InputState::new();
            if f % 60 < 4 {
                input.press(0, Button::Start);
            }
            md.run_frame(&input);
            audio.clear();
            md.drain_audio(&mut audio);
        }
        println!(
            "{}: crc {:08x} pc {:#x} region {:?}",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
            md.frame().crc32(),
            md.m68k().pc(),
            md.region()
        );
    }
}
