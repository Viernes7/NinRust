//! Game Boy / Game Boy Color cartridge header parser.

use ninrust_core::SystemKind;

const LOGO: [u8; 48] = [
    0xCE, 0xED, 0x66, 0x66, 0xCC, 0x0D, 0x00, 0x0B, 0x03, 0x73, 0x00, 0x83, 0x00, 0x0C, 0x00, 0x0D,
    0x00, 0x08, 0x11, 0x1F, 0x88, 0x89, 0x00, 0x0E, 0xDC, 0xCC, 0x6E, 0xE6, 0xDD, 0xDD, 0xD9, 0x99,
    0xBB, 0xBB, 0x67, 0x63, 0x6E, 0x0E, 0xEC, 0xCC, 0xDD, 0xDC, 0x99, 0x9F, 0xBB, 0xB9, 0x33, 0x3E,
];

/// Converts bytes to a trimmed ASCII string (non-printable bytes dropped).
pub(crate) fn ascii_text(bytes: &[u8]) -> String {
    let s: String = bytes
        .iter()
        .take_while(|&&b| b != 0)
        .filter(|b| b.is_ascii_graphic() || **b == b' ')
        .map(|&b| b as char)
        .collect();
    s.trim().to_string()
}

/// Parsed Game Boy cartridge header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GbHeader {
    /// Game title.
    pub title: String,
    /// CGB flag byte (0x143).
    pub cgb_flag: u8,
    /// Cartridge type byte (0x147).
    pub cartridge_type: u8,
    /// ROM size in bytes derived from the size code.
    pub rom_size: usize,
    /// RAM size in bytes derived from the size code.
    pub ram_size: usize,
    /// Whether the header checksum matches.
    pub checksum_ok: bool,
}

/// Parses a GB/GBC header, or returns `None` when the logo does not match.
pub fn parse(data: &[u8]) -> Option<GbHeader> {
    if data.get(0x104..0x134)? != LOGO {
        return None;
    }
    let cgb_flag = *data.get(0x143)?;
    let title_end = if cgb_flag == 0x80 || cgb_flag == 0xC0 {
        0x143
    } else {
        0x144
    };
    let title = ascii_text(data.get(0x134..title_end)?);
    let cartridge_type = *data.get(0x147)?;
    let rom_code = *data.get(0x148)?;
    let rom_size = if rom_code <= 8 {
        0x8000usize << rom_code
    } else {
        0
    };
    let ram_size = match *data.get(0x149)? {
        1 => 2 * 1024,
        2 => 8 * 1024,
        3 => 32 * 1024,
        4 => 128 * 1024,
        5 => 64 * 1024,
        _ => 0,
    };
    let expected = *data.get(0x14D)?;
    let sum = data
        .get(0x134..=0x14C)?
        .iter()
        .fold(0u8, |x, &b| x.wrapping_sub(b).wrapping_sub(1));
    Some(GbHeader {
        title,
        cgb_flag,
        cartridge_type,
        rom_size,
        ram_size,
        checksum_ok: sum == expected,
    })
}

impl GbHeader {
    /// System implied by the CGB flag.
    pub fn kind(&self) -> SystemKind {
        if self.cgb_flag == 0x80 || self.cgb_flag == 0xC0 {
            SystemKind::GameBoyColor
        } else {
            SystemKind::GameBoy
        }
    }

    /// Name of the cartridge type (mapper and extras).
    pub fn cartridge_name(&self) -> String {
        let s = match self.cartridge_type {
            0x00 => "ROM ONLY",
            0x01 => "MBC1",
            0x02 => "MBC1+RAM",
            0x03 => "MBC1+RAM+BATTERY",
            0x05 => "MBC2",
            0x06 => "MBC2+BATTERY",
            0x0F => "MBC3+TIMER+BATTERY",
            0x10 => "MBC3+TIMER+RAM+BATTERY",
            0x11 => "MBC3",
            0x12 => "MBC3+RAM",
            0x13 => "MBC3+RAM+BATTERY",
            0x19 => "MBC5",
            0x1A => "MBC5+RAM",
            0x1B => "MBC5+RAM+BATTERY",
            0x1C => "MBC5+RUMBLE",
            0x1D => "MBC5+RUMBLE+RAM",
            0x1E => "MBC5+RUMBLE+RAM+BATTERY",
            0x20 => "MBC6",
            0x22 => "MBC7",
            0xFC => "POCKET CAMERA",
            0xFE => "HuC3",
            0xFF => "HuC1",
            other => return format!("Unknown (0x{other:02X})"),
        };
        s.to_string()
    }

    /// One-line description.
    pub fn summary(&self) -> String {
        let cgb = match self.cgb_flag {
            0xC0 => ", CGB only",
            0x80 => ", CGB compatible",
            _ => "",
        };
        format!(
            "\"{}\", {}{}, ROM {} KiB, RAM {} KiB, {}",
            self.title,
            self.cartridge_name(),
            cgb,
            self.rom_size / 1024,
            self.ram_size / 1024,
            if self.checksum_ok {
                "checksum OK"
            } else {
                "bad checksum"
            }
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a valid 32 KiB GB image.
    pub fn synthetic(cgb: u8) -> Vec<u8> {
        let mut d = vec![0u8; 0x8000];
        d[0x104..0x134].copy_from_slice(&LOGO);
        d[0x134..0x13A].copy_from_slice(b"TETRIS");
        d[0x143] = cgb;
        d[0x147] = 0x03;
        d[0x148] = 0;
        d[0x149] = 2;
        let sum = d[0x134..=0x14C]
            .iter()
            .fold(0u8, |x, &b| x.wrapping_sub(b).wrapping_sub(1));
        d[0x14D] = sum;
        d
    }

    #[test]
    fn parses_valid() {
        let h = parse(&synthetic(0)).unwrap();
        assert_eq!(h.title, "TETRIS");
        assert_eq!(h.kind(), SystemKind::GameBoy);
        assert_eq!(h.rom_size, 32 * 1024);
        assert_eq!(h.ram_size, 8 * 1024);
        assert!(h.checksum_ok);
        assert!(h.summary().contains("MBC1+RAM+BATTERY"));
        assert_eq!(
            parse(&synthetic(0xC0)).unwrap().kind(),
            SystemKind::GameBoyColor
        );
    }

    #[test]
    fn bad_checksum_and_signature() {
        let mut d = synthetic(0);
        d[0x14D] ^= 1;
        assert!(!parse(&d).unwrap().checksum_ok);
        let mut d = synthetic(0);
        d[0x104] = 0;
        assert!(parse(&d).is_none());
    }

    #[test]
    fn truncated() {
        let d = synthetic(0);
        for n in [0, 10, 0x104, 0x140, 0x14C] {
            assert!(parse(&d[..n]).is_none());
        }
    }
}
