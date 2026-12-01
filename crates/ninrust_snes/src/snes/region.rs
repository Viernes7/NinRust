//! Console region selection.

/// Video standard of the console.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnesRegion {
    /// 60 Hz, 262 lines.
    Ntsc,
    /// 50 Hz, 312 lines.
    Pal,
}

impl SnesRegion {
    /// Picks the region from the header's PAL flag.
    pub fn from_pal(pal: bool) -> Self {
        if pal { Self::Pal } else { Self::Ntsc }
    }

    /// True for 50 Hz / 312 lines.
    pub fn is_pal(self) -> bool {
        self == Self::Pal
    }

    /// Scanlines per frame.
    pub fn lines(self) -> u16 {
        if self.is_pal() { 312 } else { 262 }
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            Self::Ntsc => 0,
            Self::Pal => 1,
        }
    }

    pub(crate) fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Ntsc),
            1 => Some(Self::Pal),
            _ => None,
        }
    }
}
