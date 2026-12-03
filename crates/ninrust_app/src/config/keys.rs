//! Per-system keyboard binding tables.

use std::collections::BTreeMap;

use ninrust_core::{Button, SystemKind};
use serde::{Deserialize, Serialize};

use super::keys_default::default_keymap;

/// Systems with their own key table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeySystem {
    /// Nintendo Entertainment System.
    Nes,
    /// Super Nintendo.
    Snes,
    /// Game Boy.
    Gb,
    /// Game Boy Color.
    Gbc,
    /// Game Boy Advance.
    Gba,
    /// Sega Genesis / Mega Drive.
    Genesis,
}

const DPAD: [(&str, Button); 4] = [
    ("up", Button::Up),
    ("down", Button::Down),
    ("left", Button::Left),
    ("right", Button::Right),
];

const fn pad<const N: usize, const M: usize>(
    extra: [(&'static str, Button); M],
) -> [(&'static str, Button); N] {
    let mut out = [("", Button::Up); N];
    let mut i = 0;
    while i < 4 {
        out[i] = DPAD[i];
        i += 1;
    }
    let mut j = 0;
    while j < M {
        out[4 + j] = extra[j];
        j += 1;
    }
    out
}

static NES_GB: [(&str, Button); 8] = pad([
    ("a", Button::A),
    ("b", Button::B),
    ("select", Button::Select),
    ("start", Button::Start),
]);
// The Game Boy Color table adds the MBC7 tilt keys, read by the core as X/Y/L/R,
// and the tilt jump pop, read as Z.
static GBC: [(&str, Button); 13] = pad([
    ("a", Button::A),
    ("b", Button::B),
    ("select", Button::Select),
    ("start", Button::Start),
    ("tilt up", Button::X),
    ("tilt down", Button::Y),
    ("tilt left", Button::L),
    ("tilt right", Button::R),
    ("tilt jump", Button::Z),
]);
static GBA: [(&str, Button); 10] = pad([
    ("a", Button::A),
    ("b", Button::B),
    ("select", Button::Select),
    ("start", Button::Start),
    ("l", Button::L),
    ("r", Button::R),
]);
// The SNES core reads Y as `Button::C` and X as `Button::Z`.
static SNES: [(&str, Button); 12] = pad([
    ("b", Button::B),
    ("a", Button::A),
    ("y", Button::C),
    ("x", Button::Z),
    ("l", Button::L),
    ("r", Button::R),
    ("select", Button::Select),
    ("start", Button::Start),
]);
// The Genesis core reads X as `Button::L`, Y as `Button::R` and Mode as `Button::Select`.
static GENESIS: [(&str, Button); 12] = pad([
    ("a", Button::A),
    ("b", Button::B),
    ("c", Button::C),
    ("x", Button::L),
    ("y", Button::R),
    ("z", Button::Z),
    ("mode", Button::Select),
    ("start", Button::Start),
]);

impl KeySystem {
    /// All key systems.
    pub const ALL: [KeySystem; 6] = [
        KeySystem::Nes,
        KeySystem::Snes,
        KeySystem::Gb,
        KeySystem::Gbc,
        KeySystem::Gba,
        KeySystem::Genesis,
    ];

    /// The key table used by a core.
    pub fn from_kind(kind: SystemKind) -> Self {
        match kind {
            SystemKind::Nes => Self::Nes,
            SystemKind::Snes => Self::Snes,
            SystemKind::GameBoy => Self::Gb,
            SystemKind::GameBoyColor => Self::Gbc,
            SystemKind::GameBoyAdvance => Self::Gba,
            SystemKind::MegaDrive => Self::Genesis,
        }
    }

    /// Display name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Nes => "NES",
            Self::Snes => "SNES",
            Self::Gb => "Game Boy",
            Self::Gbc => "Game Boy Color",
            Self::Gba => "Game Boy Advance",
            Self::Genesis => "Genesis",
        }
    }

    /// Physical button labels in display order and the core button each drives.
    pub fn buttons(self) -> &'static [(&'static str, Button)] {
        match self {
            Self::Nes | Self::Gb => &NES_GB,
            Self::Gbc => &GBC,
            Self::Gba => &GBA,
            Self::Snes => &SNES,
            Self::Genesis => &GENESIS,
        }
    }
}

/// Button label (physical name) to egui key name.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KeyMap(pub BTreeMap<String, String>);

impl KeyMap {
    /// Key name bound to a label, if any.
    pub fn get(&self, label: &str) -> Option<&str> {
        self.0.get(label).map(String::as_str)
    }

    /// Binds a label to a key name.
    pub fn set(&mut self, label: &str, key: &str) {
        self.0.insert(label.to_string(), key.to_string());
    }

    /// True when nothing is bound.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Player 1 and player 2 tables of one system (`[input.x]` and `[input.x.p2]`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemKeys {
    /// Player 1 keys.
    pub p1: KeyMap,
    /// Player 2 keys (empty by default).
    pub p2: KeyMap,
}

impl SystemKeys {
    /// Default tables of a system.
    pub fn defaults(sys: KeySystem) -> Self {
        Self {
            p1: default_keymap(sys),
            p2: KeyMap::default(),
        }
    }

    /// Fills missing or blank player 1 keys; returns one warning per blank value.
    pub fn fill_defaults(&mut self, sys: KeySystem, table: &str) -> Vec<String> {
        let mut warnings = Vec::new();
        for (label, default) in default_keymap(sys).0 {
            match self.p1.get(&label) {
                None => self.p1.set(&label, &default),
                Some(v) if v.trim().is_empty() => {
                    warnings.push(format!(
                        "input.{table}.{label} is empty; using \"{default}\"."
                    ));
                    self.p1.set(&label, &default);
                }
                Some(_) => {}
            }
        }
        warnings
    }
}

#[derive(Deserialize)]
struct RawKeys {
    #[serde(default)]
    p2: KeyMap,
    #[serde(flatten)]
    p1: BTreeMap<String, String>,
}

impl<'de> Deserialize<'de> for SystemKeys {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = RawKeys::deserialize(d)?;
        Ok(Self {
            p1: KeyMap(raw.p1),
            p2: raw.p2,
        })
    }
}

impl Serialize for SystemKeys {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = s.serialize_map(None)?;
        for (k, v) in &self.p1.0 {
            map.serialize_entry(k, v)?;
        }
        if !self.p2.is_empty() {
            map.serialize_entry("p2", &self.p2)?;
        }
        map.end()
    }
}
