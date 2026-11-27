//! iNES / NES 2.0 header parser.

/// Parsed iNES header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NesHeader {
    /// PRG ROM size in bytes.
    pub prg_size: usize,
    /// CHR ROM size in bytes (0 means CHR RAM).
    pub chr_size: usize,
    /// Mapper number.
    pub mapper: u16,
    /// Whether the header uses the NES 2.0 format.
    pub nes2: bool,
    /// Vertical mirroring (false = horizontal).
    pub vertical: bool,
    /// Four-screen VRAM.
    pub four_screen: bool,
    /// Battery-backed RAM.
    pub battery: bool,
    /// 512-byte trainer present.
    pub trainer: bool,
}

/// Parses an iNES header, or returns `None` when the magic is missing.
pub fn parse(data: &[u8]) -> Option<NesHeader> {
    let h = data.get(0..16)?;
    if h.get(0..4)? != b"NES\x1A" {
        return None;
    }
    let (b4, b5, b6, b7, b8) = (h[4], h[5], h[6], h[7], h[8]);
    let nes2 = (b7 & 0x0C) == 0x08;
    let mut mapper = u16::from(b6 >> 4) | u16::from(b7 & 0xF0);
    if nes2 {
        mapper |= u16::from(b8 & 0x0F) << 8;
    }
    Some(NesHeader {
        prg_size: usize::from(b4) * 16 * 1024,
        chr_size: usize::from(b5) * 8 * 1024,
        mapper,
        nes2,
        vertical: b6 & 1 != 0,
        four_screen: b6 & 0x08 != 0,
        battery: b6 & 0x02 != 0,
        trainer: b6 & 0x04 != 0,
    })
}

impl NesHeader {
    /// One-line description.
    pub fn summary(&self) -> String {
        let mut s = format!(
            "{} mapper {}, PRG {} KiB, CHR {} KiB, ",
            if self.nes2 { "NES 2.0" } else { "iNES" },
            self.mapper,
            self.prg_size / 1024,
            self.chr_size / 1024
        );
        if self.chr_size == 0 {
            s = s.replace("CHR 0 KiB", "CHR RAM");
        }
        s.push_str(if self.four_screen {
            "four-screen"
        } else if self.vertical {
            "vertical"
        } else {
            "horizontal"
        });
        if self.battery {
            s.push_str(", battery");
        }
        if self.trainer {
            s.push_str(", trainer");
        }
        s
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a minimal iNES image with the given header bytes 4..=7.
    pub fn synthetic(prg: u8, chr: u8, b6: u8, b7: u8) -> Vec<u8> {
        let mut d = vec![0u8; 16 + usize::from(prg) * 16384 + usize::from(chr) * 8192];
        d[0..4].copy_from_slice(b"NES\x1A");
        d[4] = prg;
        d[5] = chr;
        d[6] = b6;
        d[7] = b7;
        d
    }

    #[test]
    fn parses_valid() {
        let h = parse(&synthetic(16, 32, 0x41 | 0x02, 0x00)).unwrap();
        assert_eq!(h.mapper, 4);
        assert_eq!(h.prg_size, 256 * 1024);
        assert_eq!(h.chr_size, 256 * 1024);
        assert!(h.vertical && h.battery && !h.nes2);
        assert_eq!(
            h.summary(),
            "iNES mapper 4, PRG 256 KiB, CHR 256 KiB, vertical, battery"
        );
    }

    #[test]
    fn nes2_and_chr_ram() {
        let mut d = synthetic(2, 0, 0x10, 0x08);
        d[8] = 0x01;
        let h = parse(&d).unwrap();
        assert!(h.nes2);
        assert_eq!(h.mapper, 0x101);
        assert!(h.summary().contains("CHR RAM"));
    }

    #[test]
    fn rejects() {
        let mut d = synthetic(1, 1, 0, 0);
        d[0] = b'X';
        assert!(parse(&d).is_none());
        assert!(parse(&d[..8]).is_none());
        assert!(parse(&[]).is_none());
    }
}
