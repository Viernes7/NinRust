//! Mega Drive / Genesis cartridge header parser.

use super::header_gb::ascii_text;

/// Parsed Mega Drive header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdHeader {
    /// System string (e.g. `SEGA MEGA DRIVE`).
    pub system: String,
    /// Domestic (Japanese) title.
    pub domestic_title: String,
    /// Overseas title.
    pub overseas_title: String,
    /// Region codes.
    pub region: String,
}

/// Collapses runs of spaces into one.
fn squash(s: String) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Parses a Mega Drive header, or returns `None` when `SEGA` is missing.
pub fn parse(data: &[u8]) -> Option<MdHeader> {
    let at_100 = data.get(0x100..0x104).is_some_and(|s| s == b"SEGA");
    let at_101 = data.get(0x101..0x105).is_some_and(|s| s == b"SEGA");
    if !at_100 && !at_101 {
        return None;
    }
    Some(MdHeader {
        system: squash(ascii_text(data.get(0x100..0x110)?)),
        domestic_title: squash(ascii_text(data.get(0x120..0x150)?)),
        overseas_title: squash(ascii_text(data.get(0x150..0x180)?)),
        region: ascii_text(data.get(0x1F0..0x1F3)?),
    })
}

impl MdHeader {
    /// One-line description.
    pub fn summary(&self) -> String {
        let title = if self.overseas_title.is_empty() {
            &self.domestic_title
        } else {
            &self.overseas_title
        };
        format!("\"{}\", region {}", title, self.region)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a minimal valid Mega Drive image.
    pub fn synthetic() -> Vec<u8> {
        let mut d = vec![b' '; 0x200];
        d[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
        d[0x150..0x157].copy_from_slice(b"SONIC 1");
        d[0x1F0..0x1F3].copy_from_slice(b"JUE");
        d
    }

    #[test]
    fn parses_valid() {
        let h = parse(&synthetic()).unwrap();
        assert_eq!(h.system, "SEGA MEGA DRIVE");
        assert_eq!(h.overseas_title, "SONIC 1");
        assert_eq!(h.summary(), "\"SONIC 1\", region JUE");
    }

    #[test]
    fn fallback_and_offset_101() {
        let mut d = synthetic();
        d[0x100] = b' ';
        d[0x101..0x105].copy_from_slice(b"SEGA");
        assert!(parse(&d).is_some());
        let mut d = synthetic();
        d[0x150..0x180].fill(b' ');
        d[0x120..0x123].copy_from_slice(b"ABC");
        assert!(parse(&d).unwrap().summary().contains("ABC"));
    }

    #[test]
    fn rejects_and_truncated() {
        let mut d = synthetic();
        d[0x100] = b'X';
        assert!(parse(&d).is_none());
        assert!(parse(&synthetic()[..0x150]).is_none());
        assert!(parse(&[]).is_none());
    }
}
