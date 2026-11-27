//! Video/market region of a game.

use std::fmt;

/// Region of a game or system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Region {
    /// North America / most of the Americas.
    Ntsc,
    /// Europe and others.
    Pal,
    /// Japan.
    NtscJ,
}

impl fmt::Display for Region {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Region::Ntsc => "NTSC",
            Region::Pal => "PAL",
            Region::NtscJ => "NTSC-J",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_names() {
        assert_eq!(Region::Ntsc.to_string(), "NTSC");
        assert_eq!(Region::Pal.to_string(), "PAL");
        assert_eq!(Region::NtscJ.to_string(), "NTSC-J");
    }
}
