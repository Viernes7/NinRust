//! Console region selection.

use crate::cart::Regions;

/// Console region: video standard and the "overseas" version bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MdRegion {
    /// Genesis: NTSC, overseas.
    UsaNtsc,
    /// Mega Drive: NTSC, domestic (Japan).
    JapanNtsc,
    /// Mega Drive: PAL, overseas.
    EuropePal,
}

impl MdRegion {
    /// Picks the region from the header: USA, else Japan, else Europe.
    pub fn detect(codes: &Regions) -> Self {
        if codes.usa {
            Self::UsaNtsc
        } else if codes.japan {
            Self::JapanNtsc
        } else if codes.europe {
            Self::EuropePal
        } else {
            Self::UsaNtsc
        }
    }

    /// True for 50 Hz / 313 lines.
    pub fn is_pal(self) -> bool {
        self == Self::EuropePal
    }

    /// True when the version register reports an overseas console.
    pub fn is_overseas(self) -> bool {
        self != Self::JapanNtsc
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::UsaNtsc => 0,
            Self::JapanNtsc => 1,
            Self::EuropePal => 2,
        }
    }

    pub(crate) fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::UsaNtsc),
            1 => Some(Self::JapanNtsc),
            2 => Some(Self::EuropePal),
            _ => None,
        }
    }
}
