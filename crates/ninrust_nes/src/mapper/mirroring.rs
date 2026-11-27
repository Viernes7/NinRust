//! Nametable mirroring and its mapping onto the console's nametable VRAM.

/// Size of one nametable in bytes.
pub const NAMETABLE_SIZE: usize = 0x400;

/// How the four logical nametables map onto physical VRAM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mirroring {
    /// $2000=$2400 (table 0), $2800=$2C00 (table 1).
    Horizontal,
    /// $2000=$2800 (table 0), $2400=$2C00 (table 1).
    Vertical,
    /// All four use physical table 0.
    SingleScreenA,
    /// All four use physical table 1.
    SingleScreenB,
    /// Four independent tables (4 KiB of VRAM).
    FourScreen,
}

impl Mirroring {
    /// Physical table (0-3) used by logical table `logical` (0-3).
    pub fn physical_table(self, logical: usize) -> usize {
        let logical = logical & 3;
        match self {
            Mirroring::Horizontal => logical >> 1,
            Mirroring::Vertical => logical & 1,
            Mirroring::SingleScreenA => 0,
            Mirroring::SingleScreenB => 1,
            Mirroring::FourScreen => logical,
        }
    }

    /// Index into the 4 KiB nametable VRAM for PPU address `addr`
    /// (0x2000-0x3EFF; higher bits are ignored).
    pub fn vram_index(self, addr: u16) -> usize {
        let a = usize::from(addr) & 0x0FFF;
        self.physical_table(a / NAMETABLE_SIZE) * NAMETABLE_SIZE + (a % NAMETABLE_SIZE)
    }

    /// Stable id for save states.
    pub fn to_u8(self) -> u8 {
        match self {
            Mirroring::Horizontal => 0,
            Mirroring::Vertical => 1,
            Mirroring::SingleScreenA => 2,
            Mirroring::SingleScreenB => 3,
            Mirroring::FourScreen => 4,
        }
    }

    /// Inverse of [`Mirroring::to_u8`].
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Mirroring::Horizontal),
            1 => Some(Mirroring::Vertical),
            2 => Some(Mirroring::SingleScreenA),
            3 => Some(Mirroring::SingleScreenB),
            4 => Some(Mirroring::FourScreen),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_and_vertical_layouts() {
        assert_eq!(Mirroring::Horizontal.vram_index(0x2400), 0);
        assert_eq!(Mirroring::Horizontal.vram_index(0x2800), 0x400);
        assert_eq!(Mirroring::Vertical.vram_index(0x2400), 0x400);
        assert_eq!(Mirroring::Vertical.vram_index(0x2800), 0);
        assert_eq!(Mirroring::Vertical.vram_index(0x3C05), 0x405);
    }

    #[test]
    fn single_and_four_screen() {
        assert_eq!(Mirroring::SingleScreenB.vram_index(0x2C10), 0x410);
        assert_eq!(Mirroring::FourScreen.vram_index(0x2C10), 0xC10);
    }

    #[test]
    fn id_round_trip() {
        for v in 0..5 {
            let m = Mirroring::from_u8(v).expect("valid id");
            assert_eq!(m.to_u8(), v);
        }
        assert_eq!(Mirroring::from_u8(5), None);
    }
}
