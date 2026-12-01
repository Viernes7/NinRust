//! Periodic writing of dirty battery RAM to its `.sav` file.

use std::path::{Path, PathBuf};

use ninrust_core::System;

use crate::error::AppResult;
use crate::storage::atomic::write_atomic;

/// Frames between two checks of the battery RAM dirty flag.
pub const CHECK_INTERVAL_FRAMES: u32 = 60;

/// Writes battery RAM to disk when the core reports it was modified.
#[derive(Debug)]
pub struct BatterySaver {
    path: PathBuf,
    frames: u32,
    pending: bool,
    failing: bool,
    enabled: bool,
}

impl BatterySaver {
    /// Creates a saver that writes to `path`.
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            frames: 0,
            pending: false,
            failing: false,
            enabled: true,
        }
    }

    /// Destination `.sav` file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Enables or disables writing the file (guests of a netplay session).
    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
    }

    /// True while the last write failed (a retry is pending).
    pub fn is_failing(&self) -> bool {
        self.failing
    }

    /// Counts one emulated frame; checks every [`CHECK_INTERVAL_FRAMES`].
    /// Returns `Ok(true)` when a file was written.
    pub fn on_frame(&mut self, system: &mut dyn System) -> AppResult<bool> {
        self.frames += 1;
        if self.frames < CHECK_INTERVAL_FRAMES {
            return Ok(false);
        }
        self.frames = 0;
        self.flush(system)
    }

    /// Checks now and writes if the RAM is dirty or a previous write failed.
    pub fn flush(&mut self, system: &mut dyn System) -> AppResult<bool> {
        if !self.enabled {
            let _ = system.take_battery_dirty();
            return Ok(false);
        }
        if system.take_battery_dirty() {
            self.pending = true;
        }
        if !self.pending {
            return Ok(false);
        }
        let Some(ram) = system.battery_ram() else {
            self.pending = false;
            return Ok(false);
        };
        match write_atomic(&self.path, ram) {
            Ok(()) => {
                self.pending = false;
                self.failing = false;
                Ok(true)
            }
            Err(e) => {
                self.failing = true;
                Err(e)
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use ninrust_core::{CoreResult, FrameBuffer, InputState, System, SystemInfo, SystemKind};

    /// System with settable battery RAM and dirty flag.
    pub(crate) struct FakeSystem {
        pub ram: Option<Vec<u8>>,
        pub dirty: bool,
        frame: FrameBuffer,
    }

    impl FakeSystem {
        pub fn new(ram: Option<Vec<u8>>, dirty: bool) -> Self {
            Self {
                ram,
                dirty,
                frame: FrameBuffer::new(160, 144),
            }
        }
    }

    impl System for FakeSystem {
        fn info(&self) -> SystemInfo {
            SystemInfo {
                kind: SystemKind::GameBoy,
                width: 160,
                height: 144,
                frame_rate: 59.7,
                sample_rate: 44_100,
                buttons: &[],
                max_players: 1,
            }
        }
        fn reset(&mut self) {}
        fn run_frame(&mut self, _input: &InputState) {}
        fn frame(&self) -> &FrameBuffer {
            &self.frame
        }
        fn drain_audio(&mut self, _out: &mut Vec<i16>) {}
        fn save_state(&self) -> Vec<u8> {
            Vec::new()
        }
        fn load_state(&mut self, _data: &[u8]) -> CoreResult<()> {
            Ok(())
        }
        fn battery_ram(&self) -> Option<&[u8]> {
            self.ram.as_deref()
        }
        fn take_battery_dirty(&mut self) -> bool {
            std::mem::take(&mut self.dirty)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeSystem;
    use super::*;

    fn dir(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join("ninrust-tests")
            .join(format!("battery-{name}-{}", std::process::id()))
    }

    #[test]
    fn periodic_write_only_after_interval() {
        let path = dir("periodic").join("a.sav");
        let mut saver = BatterySaver::new(path.clone());
        let mut sys = FakeSystem::new(Some(vec![1, 2, 3]), true);
        for _ in 0..CHECK_INTERVAL_FRAMES - 1 {
            assert!(!saver.on_frame(&mut sys).unwrap());
        }
        assert!(!path.exists());
        assert!(saver.on_frame(&mut sys).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), vec![1, 2, 3]);
        assert_eq!(saver.path(), path.as_path());
    }

    #[test]
    fn no_write_when_clean_or_without_ram() {
        let path = dir("clean").join("a.sav");
        let mut saver = BatterySaver::new(path.clone());
        let mut clean = FakeSystem::new(Some(vec![9]), false);
        assert!(!saver.flush(&mut clean).unwrap());
        let mut none = FakeSystem::new(None, true);
        assert!(!saver.flush(&mut none).unwrap());
        assert!(!path.exists());
    }

    #[test]
    fn flush_writes_immediately() {
        let path = dir("flush").join("a.sav");
        let mut saver = BatterySaver::new(path.clone());
        let mut sys = FakeSystem::new(Some(vec![7, 7]), true);
        assert!(saver.flush(&mut sys).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), vec![7, 7]);
        assert!(!saver.flush(&mut sys).unwrap());
    }

    #[test]
    fn retries_after_failure() {
        let base = dir("retry");
        std::fs::create_dir_all(&base).unwrap();
        let blocker = base.join("blocker");
        std::fs::write(&blocker, b"file").unwrap();
        let path = blocker.join("a.sav");
        let mut saver = BatterySaver::new(path);
        let mut sys = FakeSystem::new(Some(vec![5]), true);
        assert!(saver.flush(&mut sys).is_err());
        assert!(saver.is_failing());
        // Not dirty anymore, but the retry is still pending.
        assert!(saver.flush(&mut sys).is_err());

        let good = base.join("good.sav");
        let mut saver2 = BatterySaver::new(good.clone());
        let mut sys2 = FakeSystem::new(Some(vec![5]), true);
        saver2.pending = true;
        saver2.failing = true;
        assert!(saver2.flush(&mut sys2).unwrap());
        assert!(!saver2.is_failing());
        assert_eq!(std::fs::read(&good).unwrap(), vec![5]);
    }
}
