//! Runs a SNES ROM headless and writes the last frame as a PPM.
//!
//! `cargo run -p ninrust_snes --release --example snes_shot -- <rom .smc|.zip> <frames> <out.ppm> [start_every_n]`

use std::io::Read;
use std::time::Instant;

use ninrust_core::{Button, InputState, System};
use ninrust_snes::snes::Snes;

fn load(path: &str) -> Vec<u8> {
    let bytes = std::fs::read(path).expect("cannot read ROM");
    if !path.to_lowercase().ends_with(".zip") {
        return bytes;
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("bad zip");
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).expect("zip entry");
        let name = file.name().to_lowercase();
        if name.ends_with(".smc") || name.ends_with(".sfc") {
            file.read_to_end(&mut out).expect("cannot unzip");
            return out;
        }
    }
    panic!("no .smc/.sfc inside the zip");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: snes_shot <rom> <frames> <out.ppm> [start_every_n_frames]");
        std::process::exit(2);
    }
    let bytes = load(&args[1]);
    let frames: u32 = args[2].parse().expect("frames must be a number");
    let every: u32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut snes = Snes::from_bytes(&bytes).expect("cannot load ROM");
    let mut audio = Vec::new();
    let start = Instant::now();
    for f in 0..frames {
        let mut input = InputState::new();
        // Hold Start for 4 frames out of every period.
        if every > 0 && f % every < 4 {
            input.press(0, Button::Start);
        }
        snes.run_frame(&input);
        audio.clear();
        snes.drain_audio(&mut audio);
    }
    let secs = start.elapsed().as_secs_f64();
    std::fs::write(&args[3], snes.frame().to_ppm()).expect("cannot write PPM");
    let r = snes.cpu().regs();
    println!(
        "{} frames in {secs:.2}s = {:.1} fps, crc32 {:08x}, pc {:02x}:{:04x}",
        frames,
        f64::from(frames) / secs,
        snes.frame().crc32(),
        r.pb,
        r.pc
    );
}
