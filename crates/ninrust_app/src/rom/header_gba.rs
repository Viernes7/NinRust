//! Game Boy Advance cartridge header parser.

use super::header_gb::ascii_text;

/// Parsed GBA header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GbaHeader {
    /// Game title.
    pub title: String,
    /// Four-character game code.
    pub game_code: String,
    /// Two-character maker code.
    pub maker: String,
}

/// Parses a GBA header, or returns `None` when the signature does not match.
pub fn parse(data: &[u8]) -> Option<GbaHeader> {
    if *data.get(0xB2)? != 0x96 || data.get(0x04..0x08)? != [0x24, 0xFF, 0xAE, 0x51] {
        return None;
    }
    Some(GbaHeader {
        title: ascii_text(data.get(0xA0..0xAC)?),
        game_code: ascii_text(data.get(0xAC..0xB0)?),
        maker: ascii_text(data.get(0xB0..0xB2)?),
    })
}

impl GbaHeader {
    /// One-line description.
    pub fn summary(&self) -> String {
        format!(
            "\"{}\", code {}, maker {}",
            self.title, self.game_code, self.maker
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a minimal valid GBA image.
    pub fn synthetic() -> Vec<u8> {
        let mut d = vec![0u8; 0x400];
        d[4..8].copy_from_slice(&[0x24, 0xFF, 0xAE, 0x51]);
        d[0xA0..0xA4].copy_from_slice(b"TEST");
        d[0xAC..0xB0].copy_from_slice(b"AXYE");
        d[0xB0..0xB2].copy_from_slice(b"01");
        d[0xB2] = 0x96;
        d
    }

    #[test]
    fn parses_valid() {
        let h = parse(&synthetic()).unwrap();
        assert_eq!(h.title, "TEST");
        assert_eq!(h.game_code, "AXYE");
        assert_eq!(h.maker, "01");
        assert!(h.summary().contains("AXYE"));
    }

    #[test]
    fn rejects_and_truncated() {
        let mut d = synthetic();
        d[0xB2] = 0;
        assert!(parse(&d).is_none());
        assert!(parse(&synthetic()[..0xB0]).is_none());
        assert!(parse(&[]).is_none());
    }
}
