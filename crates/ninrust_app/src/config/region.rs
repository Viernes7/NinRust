//! The per-game region setting stored in the configuration.

use serde::{Deserialize, Deserializer, Serialize};

/// What the user wants for a game's video region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RegionChoice {
    /// Detect it (header, known ROMs, file name).
    #[default]
    Auto,
    /// Always NTSC.
    Ntsc,
    /// Always PAL.
    Pal,
}

impl RegionChoice {
    /// All choices, in menu order.
    pub const ALL: [RegionChoice; 3] = [RegionChoice::Auto, RegionChoice::Ntsc, RegionChoice::Pal];

    /// Menu label.
    pub fn label(self) -> &'static str {
        match self {
            RegionChoice::Auto => "Auto",
            RegionChoice::Ntsc => "NTSC (60 Hz)",
            RegionChoice::Pal => "PAL (50 Hz)",
        }
    }

    /// Parses `auto`, `ntsc` or `pal` (case-insensitive).
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(RegionChoice::Auto),
            "ntsc" => Some(RegionChoice::Ntsc),
            "pal" => Some(RegionChoice::Pal),
            _ => None,
        }
    }

    /// Key of a ROM in the configuration table: its CRC-32 in upper-case hex.
    pub fn key(rom_crc32: u32) -> String {
        format!("{rom_crc32:08X}")
    }
}

/// Unknown values read as Auto instead of invalidating the whole file.
impl<'de> Deserialize<'de> for RegionChoice {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(Self::parse(&text).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, parse_config};

    #[test]
    fn parse_and_labels() {
        assert_eq!(RegionChoice::parse("PAL"), Some(RegionChoice::Pal));
        assert_eq!(RegionChoice::parse(" ntsc "), Some(RegionChoice::Ntsc));
        assert_eq!(RegionChoice::parse("auto"), Some(RegionChoice::Auto));
        assert_eq!(RegionChoice::parse("secam"), None);
        assert_eq!(RegionChoice::key(0xAB), "000000AB");
        assert_eq!(RegionChoice::ALL.len(), 3);
        assert!(RegionChoice::Pal.label().contains("PAL"));
    }

    #[test]
    fn overrides_are_stored_per_crc_and_auto_removes() {
        let mut c = Config::default();
        assert_eq!(c.region_choice(0xCAA9A4EA), RegionChoice::Auto);
        c.set_region_choice(0xCAA9A4EA, RegionChoice::Pal);
        assert_eq!(c.region_choice(0xCAA9A4EA), RegionChoice::Pal);
        assert_eq!(c.region_choice(1), RegionChoice::Auto);
        c.set_region_choice(0xCAA9A4EA, RegionChoice::Auto);
        assert!(c.region_overrides.is_empty());
    }

    #[test]
    fn overrides_round_trip_through_toml() {
        let mut c = Config::default();
        c.set_region_choice(0xCAA9A4EA, RegionChoice::Pal);
        c.set_region_choice(0x1234, RegionChoice::Ntsc);
        let text = toml::to_string_pretty(&c).unwrap();
        assert!(text.contains("CAA9A4EA = \"pal\""), "{text}");
        assert_eq!(parse_config(&text).unwrap(), c);
    }

    #[test]
    fn unknown_value_reads_as_auto_without_breaking_the_file() {
        let c =
            parse_config("[video]\nscale = 4\n[region_overrides]\n00000001 = \"secam\"\n").unwrap();
        assert_eq!(c.video.scale, 4);
        assert_eq!(c.region_choice(1), RegionChoice::Auto);
    }
}
