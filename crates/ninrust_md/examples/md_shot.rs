//! Runs a Mega Drive ROM headless and writes the last frame as a PPM.
//!
//! `cargo run -p ninrust_md --release --example md_shot -- <rom> <frames> <out.ppm> [start_every_n]`

use std::time::Instant;

use ninrust_core::{Button, InputState, System};
use ninrust_md::md::MegaDrive;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: md_shot <rom> <frames> <out.ppm> [start_every_n_frames]");
        std::process::exit(2);
    }
    let bytes = std::fs::read(&args[1]).expect("cannot read ROM");
    let frames: u32 = args[2].parse().expect("frames must be a number");
    let every: u32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut md = MegaDrive::from_bytes(&bytes).expect("cannot load ROM");
    let mut audio = Vec::new();
    let start = Instant::now();
    for f in 0..frames {
        let mut input = InputState::new();
        // Hold Start for 4 frames out of every period.
        if every > 0 && f % every < 4 {
            input.press(0, Button::Start);
        }
        md.run_frame(&input);
        audio.clear();
        md.drain_audio(&mut audio);
    }
    let secs = start.elapsed().as_secs_f64();
    std::fs::write(&args[3], md.frame().to_ppm()).expect("cannot write PPM");
    println!(
        "{} frames in {secs:.2}s = {:.1} fps, crc32 {:08x}, pc {:#x}",
        frames,
        f64::from(frames) / secs,
        md.frame().crc32(),
        md.m68k().pc()
    );
}
