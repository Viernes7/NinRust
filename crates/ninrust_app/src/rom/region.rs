//! Region (NTSC / PAL) detection for NES ROMs.
//!
//! Almost no dump declares its region in the header, so the order is:
//!
//! 1. NES 2.0 header: byte 12, bits 0-1 (`1` = PAL; `0` NTSC, `2` multi-region
//!    and `3` Dendy all run as NTSC for now). The header is authoritative.
//! 2. iNES header: byte 9 bit 0, only trusted when bytes 11-15 are all zero
//!    (older tools left garbage there). A clear bit says nothing, so the search goes on.
//! 3. A tiny built-in list of dumps known to be PAL whose names carry no tag
//!    ([`KNOWN_PAL_CRC32`]).
//! 4. Country tags in the file name, case-insensitive, inside parentheses
//!    (see [`PAL_TAGS`] and [`NTSC_TAGS`]; an NTSC tag such as `(UE)` or `(U)` wins).
//! 5. Default: NTSC.
//!
//! The user's per-game override ([`crate::config::RegionChoice`]) is applied on
//! top of the detection by [`resolve`].

use ninrust_nes::Region;

use crate::config::RegionChoice;

/// Dumps known to be PAL although neither the header nor the name says so
/// (CRC-32 of the whole file). Keep this list tiny.
pub const KNOWN_PAL_CRC32: &[u32] = &[
    0xCAA9_A4EA, // Knight Rider (Choques!) - cycle-timed road effect written for PAL.
];

/// Parenthesized file-name tags that mean a PAL release (lowercase).
///
/// Europe/Australia, plus the countries commonly released on PAL hardware.
pub const PAL_TAGS: &[&str] = &[
    "e",
    "europe",
    "eu",
    "pal",
    "a",
    "australia",
    "g",
    "germany",
    "f",
    "france",
    "s",
    "spain",
    "i",
    "italy",
    "sweden",
    "uk",
];

/// Tags that mean an NTSC (or multi-region, NTSC-first) release (lowercase).
/// They take precedence over [`PAL_TAGS`] in the same name, e.g. `(UE)`.
pub const NTSC_TAGS: &[&str] = &[
    "u", "usa", "us", "j", "japan", "ju", "je", "ue", "jue", "w", "world", "ntsc",
];

/// Where the detected region came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionSource {
    /// The iNES / NES 2.0 header.
    Header,
    /// The built-in list of known PAL dumps.
    KnownRom,
    /// A tag in the file name.
    FileName,
    /// Nothing found: NTSC is assumed.
    Default,
}

impl RegionSource {
    /// Short text for the user interface.
    pub fn label(self) -> &'static str {
        match self {
            RegionSource::Header => "ROM header",
            RegionSource::KnownRom => "known ROM",
            RegionSource::FileName => "file name",
            RegionSource::Default => "default",
        }
    }
}

/// Result of [`detect`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detection {
    /// The detected region.
    pub region: Region,
    /// What decided it.
    pub source: RegionSource,
}

/// The region a game actually runs with, and how it was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionInfo {
    /// Region the machine is built with.
    pub active: Region,
    /// What automatic detection found.
    pub detected: Detection,
    /// The user's per-game setting.
    pub choice: RegionChoice,
}

impl RegionInfo {
    /// True when the user's choice (not detection) decided the region.
    pub fn is_override(&self) -> bool {
        self.choice != RegionChoice::Auto
    }

    /// Text such as `PAL (file name)` or `PAL (manual)`.
    pub fn describe(&self) -> String {
        if self.is_override() {
            format!("{} (manual)", self.active)
        } else {
            format!("{} ({})", self.active, self.detected.source.label())
        }
    }
}

/// Region declared by the header, if any (see the module documentation).
pub fn header_region(data: &[u8]) -> Option<Region> {
    let h = data.get(0..16)?;
    if &h[0..4] != b"NES\x1A" {
        return None;
    }
    if h[7] & 0x0C == 0x08 {
        // NES 2.0: 1 = PAL; 0 = NTSC, 2 = multi-region, 3 = Dendy -> NTSC.
        return Some(if h[12] & 3 == 1 {
            Region::Pal
        } else {
            Region::Ntsc
        });
    }
    if h[11..16].iter().all(|&b| b == 0) && h[9] & 1 != 0 {
        return Some(Region::Pal);
    }
    None
}

/// Region implied by the country tags in a file name, if any.
pub fn name_region(name: &str) -> Option<Region> {
    let (mut pal, mut ntsc) = (false, false);
    let mut rest = name;
    while let Some(open) = rest.find('(') {
        let Some(len) = rest[open..].find(')') else {
            break;
        };
        for tag in rest[open + 1..open + len].split(',') {
            let tag = tag.trim().to_ascii_lowercase();
            pal |= PAL_TAGS.contains(&tag.as_str());
            ntsc |= NTSC_TAGS.contains(&tag.as_str());
        }
        rest = &rest[open + len + 1..];
    }
    match (pal, ntsc) {
        (_, true) => Some(Region::Ntsc),
        (true, false) => Some(Region::Pal),
        _ => None,
    }
}

/// Detects the region of a NES ROM from its bytes, CRC-32 and the names it is
/// known by (inner file stem, archive or file name).
pub fn detect(data: &[u8], crc32: u32, names: &[&str]) -> Detection {
    let found = |region, source| Detection { region, source };
    if let Some(region) = header_region(data) {
        return found(region, RegionSource::Header);
    }
    if KNOWN_PAL_CRC32.contains(&crc32) {
        return found(Region::Pal, RegionSource::KnownRom);
    }
    if let Some(region) = names.iter().find_map(|n| name_region(n)) {
        return found(region, RegionSource::FileName);
    }
    found(Region::Ntsc, RegionSource::Default)
}

/// Applies the user's per-game choice on top of the detection.
pub fn resolve(choice: RegionChoice, detected: Detection) -> RegionInfo {
    let active = match choice {
        RegionChoice::Auto => detected.region,
        RegionChoice::Ntsc => Region::Ntsc,
        RegionChoice::Pal => Region::Pal,
    };
    RegionInfo {
        active,
        detected,
        choice,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(b7: u8, b9: u8, b12: u8, tail: u8) -> Vec<u8> {
        let mut d = vec![0u8; 16];
        d[0..4].copy_from_slice(b"NES\x1A");
        d[4] = 1;
        d[5] = 1;
        d[7] = b7;
        d[9] = b9;
        d[12] = b12;
        d[15] = tail;
        d
    }

    #[test]
    fn nes2_byte_12_is_authoritative() {
        assert_eq!(header_region(&header(0x08, 0, 1, 0)), Some(Region::Pal));
        for ntsc in [0u8, 2, 3] {
            assert_eq!(header_region(&header(0x08, 0, ntsc, 0)), Some(Region::Ntsc));
        }
        // NES 2.0 says NTSC even when the name says Europe.
        let d = detect(&header(0x08, 0, 0, 0), 1, &["Game (E)"]);
        assert_eq!((d.region, d.source), (Region::Ntsc, RegionSource::Header));
    }

    #[test]
    fn ines_byte_9_needs_clean_padding() {
        assert_eq!(header_region(&header(0, 1, 0, 0)), Some(Region::Pal));
        assert_eq!(header_region(&header(0, 1, 0, 7)), None, "garbage in 11-15");
        assert_eq!(
            header_region(&header(0, 0, 0, 0)),
            None,
            "clear bit proves nothing"
        );
        assert_eq!(header_region(b"not a rom at all"), None);
        assert_eq!(header_region(&[]), None);
    }

    #[test]
    fn file_name_tags() {
        for name in [
            "Golf (E) [!]",
            "game (Europe)",
            "x (EU)",
            "x (pal)",
            "x (A)",
            "x (Australia)",
            "x (G)",
            "x (F)",
            "x (S)",
            "x (I)",
            "x (Spain)",
            "x (Germany)",
            "x (France)",
            "x (Italy)",
            "x (Sweden)",
            "x (UK)",
            "x (Rev A) (e)",
            "x (Europe, Australia)",
        ] {
            assert_eq!(name_region(name), Some(Region::Pal), "{name}");
        }
        for name in [
            "Contra",
            "Abadox (U) [!]",
            "x (USA)",
            "x (JU)",
            "x (UE)",
            "x (Japan, Europe)",
            "x (NTSC)",
            "Earthbound Zero  (SPA)",
            "x (Hack)",
            "x [E]",
            "x (E",
            "Knight Rider (Choques!)",
        ] {
            assert!(
                name_region(name).is_none_or(|r| r == Region::Ntsc),
                "{name}"
            );
        }
        assert_eq!(name_region("x (UE)"), Some(Region::Ntsc), "NTSC tag wins");
    }

    #[test]
    fn precedence_header_then_known_then_name_then_default() {
        let plain = header(0, 0, 0, 0);
        let pal_header = header(0, 1, 0, 0);
        let d = detect(&pal_header, 0, &["x (U)"]);
        assert_eq!((d.region, d.source), (Region::Pal, RegionSource::Header));
        let d = detect(&plain, KNOWN_PAL_CRC32[0], &["Knight Rider (Choques!)"]);
        assert_eq!((d.region, d.source), (Region::Pal, RegionSource::KnownRom));
        let d = detect(&plain, 5, &["Game", "Other (E)"]);
        assert_eq!((d.region, d.source), (Region::Pal, RegionSource::FileName));
        let d = detect(&plain, 5, &["Game"]);
        assert_eq!((d.region, d.source), (Region::Ntsc, RegionSource::Default));
    }

    #[test]
    fn user_choice_overrides_detection() {
        let detected = detect(&header(0, 0, 0, 0), 5, &["Golf (E)"]);
        assert_eq!(detected.region, Region::Pal);
        let auto = resolve(RegionChoice::Auto, detected);
        assert_eq!(auto.active, Region::Pal);
        assert!(!auto.is_override());
        assert_eq!(auto.describe(), "PAL (file name)");
        let ntsc = resolve(RegionChoice::Ntsc, detected);
        assert_eq!(ntsc.active, Region::Ntsc);
        assert_eq!(ntsc.describe(), "NTSC (manual)");
        let plain = detect(&header(0, 0, 0, 0), 5, &["Game"]);
        assert_eq!(resolve(RegionChoice::Pal, plain).active, Region::Pal);
        assert_eq!(resolve(RegionChoice::Auto, plain).active, Region::Ntsc);
    }
}
