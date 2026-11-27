//! Video/clock region of the console: NTSC (2A03 + 2C02) or PAL (2A07 + 2C07).
//!
//! Every region-dependent constant of the core lives here so the PPU, APU and
//! bus agree on one source of truth.

use std::fmt;

/// Console timing region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Region {
    /// NTSC: 1.789773 MHz CPU, 262 scanlines, 3 PPU dots per CPU cycle.
    #[default]
    Ntsc,
    /// PAL: 1.662607 MHz CPU, 312 scanlines, 3.2 PPU dots per CPU cycle.
    Pal,
}

/// CPU clock of the NTSC 2A03 in Hz.
pub const CPU_CLOCK_NTSC: f64 = 1_789_772.727_272_7;
/// CPU clock of the PAL 2A07 in Hz.
pub const CPU_CLOCK_PAL: f64 = 1_662_607.03;

/// Dots per scanline (both regions).
pub const DOTS_PER_LINE: u32 = 341;

impl Region {
    /// True for PAL.
    pub fn is_pal(self) -> bool {
        self == Region::Pal
    }

    /// CPU clock in Hz.
    pub fn cpu_clock(self) -> f64 {
        match self {
            Region::Ntsc => CPU_CLOCK_NTSC,
            Region::Pal => CPU_CLOCK_PAL,
        }
    }

    /// Scanlines per frame (262 NTSC, 312 PAL).
    pub fn scanlines(self) -> u16 {
        match self {
            Region::Ntsc => 262,
            Region::Pal => 312,
        }
    }

    /// Index of the pre-render scanline (the last one of the frame).
    pub fn pre_render_line(self) -> u16 {
        self.scanlines() - 1
    }

    /// CPU cycles per frame: 29780.5 NTSC (odd-frame skip excluded from the
    /// average), 33247.5 PAL.
    pub fn cycles_per_frame(self) -> f64 {
        match self {
            Region::Ntsc => 29_780.5,
            Region::Pal => 33_247.5,
        }
    }

    /// Frame rate in Hz.
    pub fn frame_rate(self) -> f64 {
        self.cpu_clock() / self.cycles_per_frame()
    }

    /// Short display name.
    pub fn name(self) -> &'static str {
        match self {
            Region::Ntsc => "NTSC",
            Region::Pal => "PAL",
        }
    }
}

impl fmt::Display for Region {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ntsc_and_pal_parameters() {
        assert_eq!(Region::Ntsc.scanlines(), 262);
        assert_eq!(Region::Ntsc.pre_render_line(), 261);
        assert_eq!(Region::Pal.scanlines(), 312);
        assert_eq!(Region::Pal.pre_render_line(), 311);
        assert!((Region::Ntsc.frame_rate() - 60.0988).abs() < 1e-3);
        assert!((Region::Pal.frame_rate() - 50.0070).abs() < 1e-3);
    }

    #[test]
    fn default_is_ntsc_and_displays() {
        assert_eq!(Region::default(), Region::Ntsc);
        assert_eq!(Region::Pal.to_string(), "PAL");
    }
}
