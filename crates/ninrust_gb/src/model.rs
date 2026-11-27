//! Hardware model emulated for a cartridge: original Game Boy or Game Boy Color.

/// Hardware model. Cartridges with CGB flag bit 7 set (0x80 or 0xC0) run as
/// `Cgb`; every other cartridge runs as `Dmg`, exactly like phase F2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Model {
    /// Original Game Boy (four grey shades, single speed).
    #[default]
    Dmg,
    /// Game Boy Color in CGB mode (colour palettes, banks, double speed).
    Cgb,
}

impl Model {
    /// Model for a header CGB flag byte (0x0143).
    pub fn from_cgb_flag(flag: u8) -> Self {
        if flag & 0x80 != 0 {
            Model::Cgb
        } else {
            Model::Dmg
        }
    }

    /// Whether this is the Game Boy Color model.
    pub fn is_cgb(self) -> bool {
        self == Model::Cgb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_selects_model() {
        assert_eq!(Model::from_cgb_flag(0x00), Model::Dmg);
        assert_eq!(Model::from_cgb_flag(0x80), Model::Cgb);
        assert_eq!(Model::from_cgb_flag(0xC0), Model::Cgb);
        assert!(Model::Cgb.is_cgb() && !Model::Dmg.is_cgb());
    }
}
