//! Headless execution: runs a system for N frames without a window.

use std::path::Path;

use ninrust_core::{InputState, System, TestPatternSystem};

use crate::cli::HeadlessOptions;
use crate::error::{AppError, AppResult};
use crate::storage::atomic::write_atomic;
use crate::texts;

/// Summary of a headless run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlessReport {
    /// Frames executed.
    pub frames: u64,
    /// CRC-32 of the last frame.
    pub frame_crc32: u32,
    /// Total audio samples produced.
    pub audio_samples: u64,
    /// Total serial bytes produced.
    pub serial_bytes: usize,
}

fn write_file(path: &Path, data: &[u8]) -> AppResult<()> {
    std::fs::write(path, data).map_err(|e| AppError::io(path, e))
}

/// Runs `system` for `opts.frames` frames as fast as possible.
pub fn run_system(system: &mut dyn System, opts: &HeadlessOptions) -> AppResult<HeadlessReport> {
    if let Some(path) = &opts.load_state {
        let data = std::fs::read(path).map_err(|e| AppError::io(path, e))?;
        system.load_state(&data)?;
    }
    let input = InputState::new();
    let mut audio: Vec<i16> = Vec::new();
    let mut serial: Vec<u8> = Vec::new();
    let mut audio_samples: u64 = 0;
    for _ in 0..opts.frames {
        system.run_frame(&input);
        audio.clear();
        system.drain_audio(&mut audio);
        audio_samples += audio.len() as u64;
        system.drain_serial(&mut serial);
    }
    if let Some(path) = &opts.save_state {
        write_atomic(path, &system.save_state())?;
    }
    if let Some(path) = &opts.dump_frame {
        write_file(path, &system.frame().to_ppm())?;
    }
    if let Some(path) = &opts.serial_out {
        write_file(path, &serial)?;
    }
    Ok(HeadlessReport {
        frames: opts.frames,
        frame_crc32: system.frame().crc32(),
        audio_samples,
        serial_bytes: serial.len(),
    })
}

/// Runs the headless mode with the built-in test pattern system.
pub fn run(opts: &HeadlessOptions) -> AppResult<HeadlessReport> {
    if opts.input.is_some() {
        return Err(AppError::Usage(texts::REPLAY_NOT_AVAILABLE.into()));
    }
    if let Some(path) = &opts.rom {
        let loaded = crate::rom::load_rom(path)?;
        let mut system = crate::emu::create_system(&loaded)?;
        return run_system(system.as_mut(), opts);
    }
    let mut system = TestPatternSystem::new();
    run_system(&mut system, opts)
}

/// Formats the report as four `key=value` lines.
pub fn format_report(r: &HeadlessReport) -> String {
    format!(
        "frames={}\nframe_crc32={:08X}\naudio_samples={}\nserial_bytes={}",
        r.frames, r.frame_crc32, r.audio_samples, r.serial_bytes
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(frames: u64) -> HeadlessOptions {
        HeadlessOptions {
            frames,
            ..HeadlessOptions::default()
        }
    }

    #[test]
    fn deterministic_and_audio() {
        let a = run(&opts(10)).unwrap();
        let b = run(&opts(10)).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.frames, 10);
        assert!(a.audio_samples > 0 && a.audio_samples % 2 == 0);
    }

    #[test]
    fn dump_frame_writes_ppm() {
        let dir = std::env::temp_dir().join("ninrust-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("frame-{}.ppm", std::process::id()));
        let o = HeadlessOptions {
            dump_frame: Some(path.clone()),
            ..opts(2)
        };
        run(&o).unwrap();
        let data = std::fs::read(&path).unwrap();
        assert!(data.starts_with(b"P6\n160 144\n255\n"));
        assert_eq!(data.len(), 15 + 160 * 144 * 3);
    }

    fn state_path(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("ninrust-tests");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(format!("{name}-{}.state", std::process::id()))
    }

    #[test]
    fn save_and_load_state_continue_identically() {
        let path = state_path("resume");
        let straight = run(&opts(20)).unwrap();
        let save = HeadlessOptions {
            save_state: Some(path.clone()),
            ..opts(10)
        };
        run(&save).unwrap();
        let load = HeadlessOptions {
            load_state: Some(path),
            ..opts(10)
        };
        let mut system = TestPatternSystem::new();
        let resumed = run_system(&mut system, &load).unwrap();
        assert_eq!(resumed.frame_crc32, straight.frame_crc32);
    }

    #[test]
    fn corrupt_state_is_an_error() {
        let path = state_path("corrupt");
        std::fs::write(&path, b"garbage").unwrap();
        let o = HeadlessOptions {
            load_state: Some(path),
            ..opts(1)
        };
        assert!(run(&o).is_err());
        let missing = HeadlessOptions {
            load_state: Some("definitely-missing.state".into()),
            ..opts(1)
        };
        assert!(run(&missing).is_err());
    }

    #[test]
    fn report_format() {
        let r = HeadlessReport {
            frames: 3,
            frame_crc32: 0xAB,
            audio_samples: 4,
            serial_bytes: 5,
        };
        assert_eq!(
            format_report(&r),
            "frames=3\nframe_crc32=000000AB\naudio_samples=4\nserial_bytes=5"
        );
    }

    #[test]
    fn runs_a_game_boy_rom_file() {
        let dir = std::env::temp_dir().join("ninrust-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("headless-{}.gb", std::process::id()));
        std::fs::write(&path, crate::rom::header_gb::tests::synthetic(0)).unwrap();
        let o = HeadlessOptions {
            rom: Some(path),
            ..opts(3)
        };
        let a = run(&o).unwrap();
        assert_eq!(a.frames, 3);
        assert_eq!(a, run(&o).unwrap());
    }

    #[test]
    fn missing_rom_file_is_an_error() {
        let o = HeadlessOptions {
            rom: Some("definitely-missing.gb".into()),
            ..opts(1)
        };
        assert!(run(&o).is_err());
    }
}
