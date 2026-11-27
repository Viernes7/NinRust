//! Startup and teardown services: paths, config, audio and emulation thread.

use std::path::{Path, PathBuf};

use ninrust_core::System;

use super::messages::Messages;
use crate::audio::{self, AudioControl, AudioOutput};
use crate::config::{Config, load_or_create, save_config};
use crate::emu::{self, EmuCommand, EmuHandle};
use crate::rom::load_rom;
use crate::storage::paths::AppPaths;
use crate::{logging, texts};

/// Sample rate assumed for the initial test pattern.
const INITIAL_SAMPLE_RATE: u32 = 48_000;

/// Paths and configuration loaded before the window exists.
pub struct Preflight {
    /// Application folders.
    pub paths: AppPaths,
    /// Loaded (or default) configuration.
    pub config: Config,
    /// Problems found while loading.
    pub messages: Messages,
}

/// Loads paths, log file and configuration; problems become messages.
pub fn prepare() -> Preflight {
    let mut messages = Messages::new();
    let mut paths = match AppPaths::from_env() {
        Ok(p) => p,
        Err(e) => {
            messages.error(e.to_string());
            AppPaths::with_root(std::env::temp_dir().join(texts::APP_NAME))
        }
    };
    if let Err(e) = paths.ensure_dirs() {
        messages.error(e.to_string());
    }
    if let Err(e) = logging::init_file(&paths.logs_dir()) {
        messages.error(e.to_string());
    }
    let config = match load_or_create(&paths.config_file()) {
        Ok(loaded) => {
            for w in loaded.warnings {
                messages.warn(w);
            }
            loaded.config
        }
        Err(e) => {
            messages.error(e.to_string());
            Config::default()
        }
    };
    if !config.paths.saves_dir.trim().is_empty() {
        paths.set_saves_dir(PathBuf::from(&config.paths.saves_dir));
    }
    Preflight {
        paths,
        config,
        messages,
    }
}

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
}

impl Session {
    /// Starts the test pattern, with audio when a device is available.
    pub fn new(paths: AppPaths, config: Config, messages: &mut Messages) -> Self {
        let control = AudioControl::new(config.audio.volume, config.audio.muted);
        let mut session = Self {
            paths,
            config,
            control,
            rom_name: None,
            emu: None,
            audio: None,
            audio_error_shown: false,
        };
        session.start_system(emu::test_pattern(), INITIAL_SAMPLE_RATE, messages);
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
    pub fn open_rom(&mut self, path: &Path, messages: &mut Messages) -> bool {
        let loaded = match load_rom(path) {
            Ok(l) => l,
            Err(e) => return fail(messages, e),
        };
        let system = match emu::create_system(&loaded) {
            Ok(s) => s,
            Err(e) => return fail(messages, e),
        };
        if let Some(dir) = path.parent() {
            self.config.paths.last_rom_dir = dir.to_string_lossy().into_owned();
        }
        let rate = system.info().sample_rate;
        self.start_system(system, rate, messages);
        self.rom_name = Some(loaded.rom.name().to_string());
        true
    }

    fn start_system(&mut self, system: Box<dyn System>, rate: u32, messages: &mut Messages) {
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
        match EmuHandle::spawn(system, sink) {
            Ok(handle) => self.emu = Some(handle),
            Err(e) => {
                messages.error(e.to_string());
            }
        }
    }

    /// Stops emulation and audio and saves the configuration.
    pub fn shutdown(&mut self) {
        if let Some(mut emu) = self.emu.take() {
            emu.shutdown();
        }
        self.audio = None;
        if let Err(e) = save_config(&self.paths.config_file(), &self.config) {
            logging::error(&e.to_string());
        }
    }
}

fn fail(messages: &mut Messages, error: crate::AppError) -> bool {
    messages.error(error.to_string());
    false
}
