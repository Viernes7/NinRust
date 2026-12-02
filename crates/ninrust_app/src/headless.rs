//! Headless execution: runs a system for N frames without a window.

use std::path::Path;

use ninrust_core::{Button, InputState, Replay, System, TestPatternSystem};

use crate::cli::HeadlessOptions;
use crate::error::{AppError, AppResult};
use crate::storage::atomic::write_atomic;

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

/// Frames Start stays pressed on each `--press-start` pulse.
const START_HOLD_FRAMES: u64 = 6;

fn write_file(path: &Path, data: &[u8]) -> AppResult<()> {
    std::fs::write(path, data).map_err(|e| AppError::io(path, e))
}

/// Runs `system` for `opts.frames` frames as fast as possible.
pub fn run_system(system: &mut dyn System, opts: &HeadlessOptions) -> AppResult<HeadlessReport> {
    let replay = match &opts.input {
        Some(path) => {
            let data = std::fs::read(path).map_err(|e| AppError::io(path, e))?;
            let replay = Replay::decode(&data)?;
            system.load_state(replay.start_state())?;
            Some(replay)
        }
        None => None,
    };
    if let Some(path) = &opts.load_state {
        let data = std::fs::read(path).map_err(|e| AppError::io(path, e))?;
        system.load_state(&data)?;
    }
    let frames = match &replay {
        Some(r) if !opts.frames_explicit => r.len() as u64,
        _ => opts.frames,
    };
    let empty = InputState::new();
    let mut audio: Vec<i16> = Vec::new();
    let mut serial: Vec<u8> = Vec::new();
    let mut audio_samples: u64 = 0;
    if let Some(dir) = &opts.dump_dir {
        std::fs::create_dir_all(dir).map_err(|e| AppError::io(dir, e))?;
    }
    for i in 0..frames {
        let mut input = replay
            .as_ref()
            .and_then(|r| r.frame(i as usize))
            .unwrap_or(empty);
        if let Some(period) = opts.press_start {
            if i >= period && i % period < START_HOLD_FRAMES {
                input.set_mask(0, input.mask(0) | Button::Start.bit());
            }
        }
        system.run_frame(&input);
        audio.clear();
        system.drain_audio(&mut audio);
        audio_samples += audio.len() as u64;
        system.drain_serial(&mut serial);
        if let Some(dir) = &opts.dump_dir {
            if opts.dump_at.contains(&(i + 1)) {
                write_file(
                    &dir.join(format!("f{:05}.ppm", i + 1)),
                    &system.frame().to_ppm(),
                )?;
            }
        }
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
        frames,
        frame_crc32: system.frame().crc32(),
        audio_samples,
        serial_bytes: serial.len(),
    })
}

/// Runs the headless mode with the built-in test pattern system.
pub fn run(opts: &HeadlessOptions) -> AppResult<HeadlessReport> {
    if let Some(path) = &opts.rom {
        let loaded = crate::rom::load_rom(path)?;
        let mut system = crate::emu::create_system_with(&loaded, opts.region)?;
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

    fn inputs() -> Vec<InputState> {
        (0..40u16)
            .map(|i| {
                let mut s = InputState::new();
                s.set_mask(0, (1u16 << (i % 4)) | u16::from(i % 7 == 0));
                s
            })
            .collect()
    }

    fn replay_file(name: &str, frames: &[InputState]) -> std::path::PathBuf {
        let mut r = Replay::new(1, TestPatternSystem::new().save_state());
        for f in frames {
            assert!(r.push(*f));
        }
        let path = state_path(name);
        std::fs::write(&path, r.encode()).unwrap();
        path
    }

    fn direct(frames: &[InputState]) -> u32 {
        let mut s = TestPatternSystem::new();
        for f in frames {
            s.run_frame(f);
        }
        s.frame().crc32()
    }

    #[test]
    fn replay_matches_direct_run() {
        let frames = inputs();
        let o = HeadlessOptions {
            input: Some(replay_file("replay-ok", &frames)),
            ..opts(60)
        };
        let r = run(&o).unwrap();
        assert_eq!(r.frames, 40);
        assert_eq!(r.frame_crc32, direct(&frames));
    }

    #[test]
    fn explicit_frames_limit_replay() {
        let frames = inputs();
        let o = HeadlessOptions {
            input: Some(replay_file("replay-short", &frames)),
            frames_explicit: true,
            ..opts(10)
        };
        let r = run(&o).unwrap();
        assert_eq!(r.frames, 10);
        assert_eq!(r.frame_crc32, direct(&frames[..10]));
    }

    #[test]
    fn corrupt_replay_is_an_error() {
        let path = state_path("replay-bad");
        std::fs::write(&path, b"garbage").unwrap();
        let o = HeadlessOptions {
            input: Some(path),
            ..opts(1)
        };
        assert!(run(&o).is_err());
    }

    #[test]
    fn dump_at_writes_expected_ppm_files() {
        let dir = std::env::temp_dir().join(format!("ninrust-dump-{}", std::process::id()));
        let rom = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test_roms/gb/dmg-acid2.gb");
        let o = HeadlessOptions {
            rom: Some(rom),
            dump_at: vec![2, 5],
            dump_dir: Some(dir.clone()),
            press_start: Some(2),
            ..opts(5)
        };
        run(&o).unwrap();
        for name in ["f00002.ppm", "f00005.ppm"] {
            let data = std::fs::read(dir.join(name)).unwrap();
            assert!(data.starts_with(b"P6\n160 144\n255\n"));
        }
        assert!(!dir.join("f00003.ppm").exists());
        std::fs::remove_dir_all(&dir).unwrap();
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
