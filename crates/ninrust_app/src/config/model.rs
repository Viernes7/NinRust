//! Configuration data model.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::keys::{KeyMap, KeySystem, SystemKeys};
use super::net_cfg::NetConfig;
use super::region::RegionChoice;

/// Whole configuration file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    /// Video settings.
    pub video: VideoConfig,
    /// Audio settings.
    pub audio: AudioConfig,
    /// Folder settings.
    pub paths: PathsConfig,
    /// Input bindings.
    pub input: InputConfig,
    /// Per-game region overrides for NES games, keyed by the ROM's CRC-32 as
    /// eight upper-case hex digits. Games set to Auto have no entry.
    pub region_overrides: BTreeMap<String, RegionChoice>,
    /// Per-game player-count overrides keyed by the ROM's CRC-32 (upper-case hex).
    pub players_overrides: BTreeMap<String, u8>,
    /// Local-network play settings.
    pub net: NetConfig,
}

/// Video settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoConfig {
    /// Integer window scale (1-8).
    pub scale: u8,
    /// Start in fullscreen.
    pub fullscreen: bool,
    /// Linear filtering instead of nearest-neighbor.
    pub smooth: bool,
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            scale: 3,
            fullscreen: false,
            smooth: false,
        }
    }
}

/// Audio settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioConfig {
    /// Master volume, 0.0 to 1.0.
    pub volume: f32,
    /// Mute all audio.
    pub muted: bool,
    /// Target audio buffer length in milliseconds.
    pub latency_ms: u32,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            volume: 0.8,
            muted: false,
            latency_ms: 60,
        }
    }
}

/// Folder settings; empty strings mean "use the default".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PathsConfig {
    /// Override for the battery saves folder.
    pub saves_dir: String,
    /// Last folder a ROM was opened from.
    pub last_rom_dir: String,
}

/// Input bindings per system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputConfig {
    /// Legacy Game Boy table, still read (F10.6: migrate).
    pub gameboy: GameBoyKeys,
    /// NES keys.
    pub nes: SystemKeys,
    /// SNES keys.
    pub snes: SystemKeys,
    /// Game Boy keys.
    pub gb: SystemKeys,
    /// Game Boy Color keys.
    pub gbc: SystemKeys,
    /// Game Boy Advance keys.
    pub gba: SystemKeys,
    /// Genesis keys.
    pub genesis: SystemKeys,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            gameboy: GameBoyKeys::default(),
            nes: SystemKeys::defaults(KeySystem::Nes),
            snes: SystemKeys::defaults(KeySystem::Snes),
            gb: SystemKeys::defaults(KeySystem::Gb),
            gbc: SystemKeys::defaults(KeySystem::Gbc),
            gba: SystemKeys::defaults(KeySystem::Gba),
            genesis: SystemKeys::defaults(KeySystem::Genesis),
        }
    }
}

impl InputConfig {
    fn table_mut(&mut self, sys: KeySystem) -> &mut SystemKeys {
        match sys {
            KeySystem::Nes => &mut self.nes,
            KeySystem::Snes => &mut self.snes,
            KeySystem::Gb => &mut self.gb,
            KeySystem::Gbc => &mut self.gbc,
            KeySystem::Gba => &mut self.gba,
            KeySystem::Genesis => &mut self.genesis,
        }
    }

    /// Fills missing or blank player 1 keys of every system.
    pub fn fill_defaults(&mut self) -> Vec<String> {
        let mut warnings = Vec::new();
        for sys in KeySystem::ALL {
            let name = table_name(sys);
            warnings.extend(self.table_mut(sys).fill_defaults(sys, name));
        }
        warnings
    }
}

fn table_name(sys: KeySystem) -> &'static str {
    match sys {
        KeySystem::Nes => "nes",
        KeySystem::Snes => "snes",
        KeySystem::Gb => "gb",
        KeySystem::Gbc => "gbc",
        KeySystem::Gba => "gba",
        KeySystem::Genesis => "genesis",
    }
}

/// Game Boy key names (egui key names).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameBoyKeys {
    /// D-pad up.
    pub up: String,
    /// D-pad down.
    pub down: String,
    /// D-pad left.
    pub left: String,
    /// D-pad right.
    pub right: String,
    /// Button A.
    pub a: String,
    /// Button B.
    pub b: String,
    /// Select button.
    pub select: String,
    /// Start button.
    pub start: String,
    /// Left shoulder button (Game Boy Advance only).
    pub l: String,
    /// Right shoulder button (Game Boy Advance only).
    pub r: String,
    /// Button C (Mega Drive only).
    #[serde(default = "default_c")]
    pub c: String,
    /// Button Z (Mega Drive only).
    #[serde(default = "default_z")]
    pub z: String,
}

fn default_c() -> String {
    "C".to_string()
}

fn default_z() -> String {
    "D".to_string()
}

impl Default for GameBoyKeys {
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            up: s("ArrowUp"),
            down: s("ArrowDown"),
            left: s("ArrowLeft"),
            right: s("ArrowRight"),
            a: s("X"),
            b: s("Z"),
            select: s("Backspace"),
            start: s("Enter"),
            l: s("A"),
            r: s("S"),
            c: default_c(),
            z: default_z(),
        }
    }
}

impl Config {
    /// Keys of a system for player 0 or 1.
    pub fn keys(&self, sys: KeySystem, player: u8) -> &KeyMap {
        let t = match sys {
            KeySystem::Nes => &self.input.nes,
            KeySystem::Snes => &self.input.snes,
            KeySystem::Gb => &self.input.gb,
            KeySystem::Gbc => &self.input.gbc,
            KeySystem::Gba => &self.input.gba,
            KeySystem::Genesis => &self.input.genesis,
        };
        if player == 0 { &t.p1 } else { &t.p2 }
    }

    /// Mutable keys of a system for player 0 or 1.
    pub fn keys_mut(&mut self, sys: KeySystem, player: u8) -> &mut KeyMap {
        let t = self.input.table_mut(sys);
        if player == 0 { &mut t.p1 } else { &mut t.p2 }
    }

    /// User-chosen player count for the ROM with this CRC-32, if any.
    pub fn players_override(&self, rom_crc32: u32) -> Option<u8> {
        self.players_overrides
            .get(&RegionChoice::key(rom_crc32))
            .copied()
    }

    /// The region setting stored for the ROM with this CRC-32 (Auto when none).
    pub fn region_choice(&self, rom_crc32: u32) -> RegionChoice {
        self.region_overrides
            .get(&RegionChoice::key(rom_crc32))
            .copied()
            .unwrap_or_default()
    }

    /// Stores the region setting of a ROM; Auto removes the entry.
    pub fn set_region_choice(&mut self, rom_crc32: u32, choice: RegionChoice) {
        let key = RegionChoice::key(rom_crc32);
        if choice == RegionChoice::Auto {
            self.region_overrides.remove(&key);
        } else {
            self.region_overrides.insert(key, choice);
        }
    }

    /// Clamps out-of-range values; returns one warning per fix.
    pub fn sanitize(&mut self) -> Vec<String> {
        let mut warnings = Vec::new();
        let defaults = Config::default();

        let scale = self.video.scale.clamp(1, 8);
        if scale != self.video.scale {
            warnings.push(format!(
                "video.scale {} is out of range (1-8); using {scale}.",
                self.video.scale
            ));
            self.video.scale = scale;
        }

        let volume = self.audio.volume;
        if volume.is_nan() {
            warnings.push("audio.volume is not a number; using the default.".to_string());
            self.audio.volume = defaults.audio.volume;
        } else if !(0.0..=1.0).contains(&volume) {
            let fixed = volume.clamp(0.0, 1.0);
            warnings.push(format!(
                "audio.volume {volume} is out of range (0.0-1.0); using {fixed}."
            ));
            self.audio.volume = fixed;
        }

        let latency = self.audio.latency_ms.clamp(20, 250);
        if latency != self.audio.latency_ms {
            warnings.push(format!(
                "audio.latency_ms {} is out of range (20-250); using {latency}.",
                self.audio.latency_ms
            ));
            self.audio.latency_ms = latency;
        }

        let d = &defaults.input.gameboy;
        let k = &mut self.input.gameboy;
        let keys = [
            ("up", &mut k.up, &d.up),
            ("down", &mut k.down, &d.down),
            ("left", &mut k.left, &d.left),
            ("right", &mut k.right, &d.right),
            ("a", &mut k.a, &d.a),
            ("b", &mut k.b, &d.b),
            ("select", &mut k.select, &d.select),
            ("start", &mut k.start, &d.start),
            ("l", &mut k.l, &d.l),
            ("r", &mut k.r, &d.r),
            ("c", &mut k.c, &d.c),
            ("z", &mut k.z, &d.z),
        ];
        for (name, value, default) in keys {
            if value.trim().is_empty() {
                warnings.push(format!(
                    "input.gameboy.{name} is empty; using \"{default}\"."
                ));
                value.clone_from(default);
            }
        }
        warnings.extend(self.input.fill_defaults());
        warnings.extend(self.net.sanitize());
        warnings.extend(self.input.fill_defaults());
        warnings.extend(self.net.sanitize());
        warnings
    }
}
