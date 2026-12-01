//! Startup and teardown services: paths, config, audio and emulation thread.

use std::path::{Path, PathBuf};

use ninrust_core::{System, SystemKind};

use super::messages::Messages;
use crate::audio::{self, AudioControl, AudioOutput};
use crate::config::{Config, RegionChoice, save_config};
use crate::emu::{self, EmuCommand, EmuHandle};
use crate::recent::RecentList;
use crate::rom::load_rom;
use crate::rom::region::RegionInfo;
use crate::storage::atomic::read_optional;
use crate::storage::paths::AppPaths;
use crate::{logging, texts};

pub use super::preflight::{Preflight, prepare};

#[path = "session_recent.rs"]
mod recent_impl;

/// Running emulation plus the services around it.
pub struct Session {
    /// Application folders.
    pub paths: AppPaths,
    /// Live configuration (saved on exit).
    pub config: Config,
    /// Volume and mute shared with the audio callback.
    pub control: AudioControl,
    /// Name of the loaded ROM, if any.
    pub rom_name: Option<String>,
    // Declared before `audio` so the thread stops before the stream drops.
    emu: Option<EmuHandle>,
    audio: Option<AudioOutput>,
    audio_error_shown: bool,
    slot: u8,
    rom_stem: Option<String>,
    rom_path: Option<PathBuf>,
    rom_crc32: u32,
    rom_len: u32,
    players: (u8, u8),
    region: Option<RegionInfo>,
    system: Option<SystemKind>,
    recent: RecentList,
}

impl Session {
    /// Creates a session with no core running (the start screen is shown).
    pub fn new(paths: AppPaths, config: Config, _messages: &mut Messages) -> Self {
        let control = AudioControl::new(config.audio.volume, config.audio.muted);
        let mut session = Self {
            paths,
            config,
            control,
            rom_name: None,
            emu: None,
            audio: None,
            audio_error_shown: false,
            slot: 0,
            rom_stem: None,
            rom_path: None,
            rom_crc32: 0,
            rom_len: 0,
            players: (1, 1),
            region: None,
            system: None,
            recent: RecentList::new(),
        };
        session.recent = RecentList::load(&session.paths);
        session
    }

    /// The running emulation thread.
    pub fn emu(&self) -> Option<&EmuHandle> {
        self.emu.as_ref()
    }

    /// Sends a command to the emulation thread, if running.
    pub fn send(&self, cmd: EmuCommand) {
        if let Some(emu) = &self.emu {
            emu.send(cmd);
        }
    }

    /// Loads a ROM and replaces the running system; on failure the current
    /// system keeps running. Returns whether the system was replaced.
    ///
    /// Once the new system exists, the old emulation thread is stopped (and
    /// its final battery flush done) before the new `.sav` is read.
    pub fn open_rom(&mut self, path: &Path, messages: &mut Messages) -> bool {
        let loaded = match load_rom(path) {
            Ok(l) => l,
            Err(e) => return fail(messages, e),
        };
        let choice = self.config.region_choice(loaded.rom.crc32());
        let region = emu::region_info(&loaded, choice);
        let mut system = match emu::create_system_with(&loaded, choice) {
            Ok(s) => s,
            Err(e) => return fail(messages, e),
        };
        if let Some(dir) = path.parent() {
            self.config.paths.last_rom_dir = dir.to_string_lossy().into_owned();
        }
        let info = system.info();
        let (rate, kind) = (info.sample_rate, info.kind);
        let players = (system.players(), info.max_players);
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "rom".to_string());
        self.save_current_thumb();
        // The old thread must be joined (final .sav flush done) before the
        // new system reads the .sav; see `stop_then`.
        let paths = &self.paths;
        let battery = stop_then(
            &mut self.emu,
            |mut old| old.shutdown(),
            || load_battery(paths, &stem, system.as_mut(), messages),
        );
        self.start_system(system, rate, battery, messages);
        self.rom_name = Some(loaded.rom.name().to_string());
        self.rom_stem = Some(stem);
        self.rom_path = Some(path.to_path_buf());
        self.rom_crc32 = loaded.rom.crc32();
        self.rom_len = u32::try_from(loaded.rom.len()).unwrap_or(u32::MAX);
        self.players = players;
        self.region = region;
        self.system = Some(kind);
        self.slot = 0;
        self.record_recent(path, kind, loaded.rom.name(), messages);
        true
    }

    /// Stops the running game and returns to the start screen.
    pub fn close_game(&mut self) {
        self.save_current_thumb();
        if let Some(mut emu) = self.emu.take() {
            emu.shutdown();
        }
        self.audio = None;
        self.rom_name = None;
        self.rom_stem = None;
        self.rom_path = None;
        self.rom_crc32 = 0;
        self.rom_len = 0;
        self.players = (1, 1);
        self.region = None;
        self.system = None;
    }

    /// Path of the loaded ROM, if any.
    pub fn rom_path(&self) -> Option<&Path> {
        self.rom_path.as_deref()
    }

    /// System of the loaded ROM (`None` while the test pattern runs).
    pub fn system(&self) -> Option<SystemKind> {
        self.system
    }

    /// CRC-32 of the loaded ROM (0 without a game).
    pub fn rom_crc32(&self) -> u32 {
        self.rom_crc32
    }

    /// Length in bytes of the loaded ROM (0 without a game).
    pub fn rom_len(&self) -> u32 {
        self.rom_len
    }

    /// Players the loaded game supports and the ceiling of its core.
    pub fn players(&self) -> (u8, u8) {
        self.players
    }

    /// Region the loaded NES game runs with (`None` for other systems or no ROM).
    pub fn region(&self) -> Option<RegionInfo> {
        self.region
    }

    /// Stores the region setting of the loaded NES game. Returns true when the
    /// game must be reloaded for it to take effect.
    pub fn set_region_choice(&mut self, choice: RegionChoice) -> bool {
        let Some(current) = self.region else {
            return false;
        };
        self.config.set_region_choice(self.rom_crc32, choice);
        current.choice != choice
    }

    /// File stem of the loaded ROM, if any.
    pub fn rom_stem(&self) -> Option<&str> {
        self.rom_stem.as_deref()
    }

    /// Asks the emulation thread to save the active slot.
    pub fn save_state(&self) {
        if let Some(stem) = &self.rom_stem {
            let path = self.paths.state_file(stem, self.slot);
            self.send(EmuCommand::SaveState {
                slot: self.slot,
                path,
            });
        }
    }

    /// Asks the emulation thread to load the active slot.
    pub fn load_state(&self) {
        if let Some(stem) = &self.rom_stem {
            let path = self.paths.state_file(stem, self.slot);
            self.send(EmuCommand::LoadState {
                slot: self.slot,
                path,
            });
        }
    }

    /// Active state slot (0..=9).
    pub fn slot(&self) -> u8 {
        self.slot
    }

    /// Whether a ROM (not the test pattern) is loaded.
    pub fn has_rom(&self) -> bool {
        self.rom_stem.is_some()
    }

    /// Selects a slot, clamped to 0..=9.
    pub fn select_slot(&mut self, slot: u8) {
        self.slot = clamp_slot(slot);
    }

    /// Selects the next slot, wrapping 9 to 0.
    pub fn next_slot(&mut self) {
        self.slot = next_slot(self.slot);
    }

    /// Selects the previous slot, wrapping 0 to 9.
    pub fn prev_slot(&mut self) {
        self.slot = prev_slot(self.slot);
    }

    fn start_system(
        &mut self,
        system: Box<dyn System>,
        rate: u32,
        battery: Option<PathBuf>,
        messages: &mut Messages,
    ) {
        if let Some(mut old) = self.emu.take() {
            old.shutdown();
        }
        self.audio = None;
        let sink = match audio::open(rate, self.config.audio.latency_ms, self.control.clone()) {
            Ok((output, sink)) => {
                self.audio = Some(output);
                Some(sink)
            }
            Err(e) => {
                if !self.audio_error_shown {
                    self.audio_error_shown = true;
                    messages.warn(texts::audio_unavailable(&e.to_string()));
                }
                None
            }
        };
        match EmuHandle::spawn(system, sink, battery) {
            Ok(handle) => self.emu = Some(handle),
            Err(e) => {
                messages.error(e.to_string());
            }
        }
    }

    /// Stops emulation and audio and saves the configuration.
    pub fn shutdown(&mut self) {
        self.save_current_thumb();
        if let Some(mut emu) = self.emu.take() {
            emu.shutdown();
        }
        self.audio = None;
        if let Err(e) = save_config(&self.paths.config_file(), &self.config) {
            logging::error(&e.to_string());
        }
    }
}

/// Reads the `.sav` of `stem` into `system` when it has battery RAM and
/// returns the path to keep flushing to.
fn load_battery(
    paths: &AppPaths,
    stem: &str,
    system: &mut dyn System,
    messages: &mut Messages,
) -> Option<PathBuf> {
    system.battery_ram()?;
    let file = paths.battery_file(stem);
    match read_optional(&file) {
        Ok(Some(data)) => {
            if let Err(e) = system.load_battery_ram(&data) {
                messages.warn(texts::battery_load_failed(&e.to_string()));
            }
        }
        Ok(None) => {}
        Err(e) => messages.warn(texts::battery_load_failed(&e.to_string())),
    }
    Some(file)
}

/// Takes the value out of `slot`, stops it, and only then runs `then`.
///
/// The old emulation thread flushes its final battery RAM to the `.sav` when
/// it stops, so the new system may only read that file after the join.
fn stop_then<T, R>(slot: &mut Option<T>, stop: impl FnOnce(T), then: impl FnOnce() -> R) -> R {
    if let Some(old) = slot.take() {
        stop(old);
    }
    then()
}

fn fail(messages: &mut Messages, error: crate::AppError) -> bool {
    messages.error(error.to_string());
    false
}

const LAST_SLOT: u8 = 9;

fn clamp_slot(slot: u8) -> u8 {
    slot.min(LAST_SLOT)
}

fn next_slot(slot: u8) -> u8 {
    if slot >= LAST_SLOT { 0 } else { slot + 1 }
}

fn prev_slot(slot: u8) -> u8 {
    if slot == 0 {
        LAST_SLOT
    } else {
        slot.min(LAST_SLOT) - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_wrap_and_clamp() {
        assert_eq!(next_slot(9), 0);
        assert_eq!(next_slot(3), 4);
        assert_eq!(prev_slot(0), 9);
        assert_eq!(prev_slot(5), 4);
        assert_eq!(clamp_slot(200), 9);
        assert_eq!(clamp_slot(4), 4);
    }

    #[test]
    fn stop_runs_before_load_and_empties_slot() {
        use std::cell::Cell;
        let step = Cell::new(0);
        let mut slot = Some(7);
        let out = stop_then(
            &mut slot,
            |v| {
                assert_eq!((v, step.get()), (7, 0));
                step.set(1);
            },
            || {
                assert_eq!(step.get(), 1);
                step.set(2);
                1
            },
        );
        assert_eq!((out, step.get()), (1, 2));
        assert!(slot.is_none());
        let mut empty: Option<i32> = None;
        assert_eq!(stop_then(&mut empty, |_| panic!("no stop"), || 2), 2);
    }
}
