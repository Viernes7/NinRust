//! The `System` trait and system metadata.

use crate::error::CoreResult;
use crate::input::{Button, InputState};
use crate::video::FrameBuffer;

/// Supported (or planned) systems.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemKind {
    /// Nintendo Game Boy.
    GameBoy,
    /// Nintendo Game Boy Color.
    GameBoyColor,
    /// Nintendo Entertainment System.
    Nes,
    /// Game Boy Advance.
    GameBoyAdvance,
    /// Sega Mega Drive / Genesis.
    MegaDrive,
    /// Super Nintendo.
    Snes,
}

impl SystemKind {
    /// All systems.
    pub const ALL: [SystemKind; 6] = [
        SystemKind::GameBoy,
        SystemKind::GameBoyColor,
        SystemKind::Nes,
        SystemKind::GameBoyAdvance,
        SystemKind::MegaDrive,
        SystemKind::Snes,
    ];

    /// Human readable name.
    pub fn display_name(self) -> &'static str {
        match self {
            SystemKind::GameBoy => "Game Boy",
            SystemKind::GameBoyColor => "Game Boy Color",
            SystemKind::Nes => "NES",
            SystemKind::GameBoyAdvance => "Game Boy Advance",
            SystemKind::MegaDrive => "Mega Drive / Genesis",
            SystemKind::Snes => "SNES",
        }
    }

    /// Lowercase ROM file extensions without the dot.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            SystemKind::GameBoy => &["gb"],
            SystemKind::GameBoyColor => &["gbc"],
            SystemKind::Nes => &["nes"],
            SystemKind::GameBoyAdvance => &["gba"],
            SystemKind::MegaDrive => &["md", "gen", "bin"],
            SystemKind::Snes => &["smc", "sfc"],
        }
    }

    /// Stable numeric id (1..=6) used in save states.
    pub fn to_u8(self) -> u8 {
        match self {
            SystemKind::GameBoy => 1,
            SystemKind::GameBoyColor => 2,
            SystemKind::Nes => 3,
            SystemKind::GameBoyAdvance => 4,
            SystemKind::MegaDrive => 5,
            SystemKind::Snes => 6,
        }
    }

    /// Inverse of [`SystemKind::to_u8`].
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(SystemKind::GameBoy),
            2 => Some(SystemKind::GameBoyColor),
            3 => Some(SystemKind::Nes),
            4 => Some(SystemKind::GameBoyAdvance),
            5 => Some(SystemKind::MegaDrive),
            6 => Some(SystemKind::Snes),
            _ => None,
        }
    }
}

/// Static description of a running system.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemInfo {
    /// System kind.
    pub kind: SystemKind,
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// Nominal frames per second (metadata for frontend pacing only).
    pub frame_rate: f64,
    /// Audio sample rate in Hz.
    pub sample_rate: u32,
    /// Buttons the system uses.
    pub buttons: &'static [Button],
    /// Ceiling of the core, 1..=4.
    pub max_players: u8,
}

/// Contract implemented by every emulation core.
pub trait System: Send {
    /// Returns static information about the system.
    fn info(&self) -> SystemInfo;
    /// Resets the system to its power-on state.
    fn reset(&mut self);
    /// Players the loaded game supports (1..=`info().max_players`).
    fn players(&self) -> u8 {
        self.info().max_players.clamp(1, 2)
    }
    /// Emulates exactly one frame.
    fn run_frame(&mut self, input: &InputState);
    /// Returns the last completed frame.
    fn frame(&self) -> &FrameBuffer;
    /// Appends interleaved stereo i16 samples produced since the last call,
    /// then clears the internal buffer.
    fn drain_audio(&mut self, out: &mut Vec<i16>);
    /// Serializes the complete emulation state.
    fn save_state(&self) -> Vec<u8>;
    /// Restores a state produced by [`System::save_state`].
    fn load_state(&mut self, data: &[u8]) -> CoreResult<()>;
    /// Battery-backed RAM to persist, if the cartridge has any.
    fn battery_ram(&self) -> Option<&[u8]> {
        None
    }
    /// Restores battery-backed RAM.
    fn load_battery_ram(&mut self, _data: &[u8]) -> CoreResult<()> {
        Ok(())
    }
    /// Returns whether battery RAM was written since the last call, then
    /// clears the flag. Restoring RAM with `load_battery_ram` does not set it.
    fn take_battery_dirty(&mut self) -> bool {
        false
    }
    /// Appends bytes sent over the serial port (used by Game Boy test ROMs).
    fn drain_serial(&mut self, _out: &mut Vec<u8>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_round_trip() {
        for k in SystemKind::ALL {
            assert_eq!(SystemKind::from_u8(k.to_u8()), Some(k));
        }
        assert_eq!(SystemKind::from_u8(0), None);
        assert_eq!(SystemKind::from_u8(7), None);
    }

    #[test]
    fn names_and_extensions() {
        assert_eq!(SystemKind::MegaDrive.display_name(), "Mega Drive / Genesis");
        assert_eq!(SystemKind::Snes.extensions(), &["smc", "sfc"]);
        for k in SystemKind::ALL {
            assert!(!k.extensions().is_empty());
        }
    }
}
