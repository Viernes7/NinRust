//! Game Boy cartridge header parsing (0x0100-0x014F).

use ninrust_core::error::{CoreError, CoreResult};

/// Minimum ROM length that still contains a complete header.
const HEADER_END: usize = 0x150;

/// Memory bank controller family used by a cartridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MbcKind {
    /// No controller: 32 KiB flat ROM, optional RAM.
    RomOnly,
    /// MBC1 (MBC1M multicarts are not supported).
    Mbc1,
    /// MBC2 with its built-in 512x4-bit RAM.
    Mbc2,
    /// MBC3, optionally with a real-time clock.
    Mbc3,
    /// MBC5, optionally with rumble.
    Mbc5,
    /// HuC1 (Hudson) with RAM and infrared.
    Huc1,
    /// MBC7 (accelerometer and EEPROM).
    Mbc7,
}

/// Decoded cartridge header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CartridgeHeader {
    /// Game title (printable ASCII, trimmed).
    pub title: String,
    /// Raw CGB flag byte (0x0143).
    pub cgb_flag: u8,
    /// Raw cartridge type byte (0x0147).
    pub cartridge_type: u8,
    /// ROM size in bytes declared by the header.
    pub rom_size: usize,
    /// External RAM size in bytes declared by the header.
    pub ram_size: usize,
    /// Whether the header checksum at 0x014D matches.
    pub header_checksum_ok: bool,
}

/// Parses the header of `rom`. A bad checksum is reported, not rejected.
pub fn parse(rom: &[u8]) -> CoreResult<CartridgeHeader> {
    if rom.len() < HEADER_END {
        return Err(CoreError::RomTooSmall {
            expected: HEADER_END,
            actual: rom.len(),
        });
    }
    let cgb_flag = rom[0x143];
    let title_end = if cgb_flag == 0x80 || cgb_flag == 0xC0 {
        0x143
    } else {
        0x144
    };
    let title: String = rom[0x134..title_end]
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| {
            if (0x20..0x7F).contains(&b) {
                char::from(b)
            } else {
                ' '
            }
        })
        .collect::<String>()
        .trim()
        .to_string();

    let rom_code = rom[0x148];
    if rom_code > 8 {
        return Err(CoreError::InvalidHeader(format!(
            "Unknown ROM size code 0x{rom_code:02X}."
        )));
    }
    let ram_code = rom[0x149];
    let ram_size = match ram_code {
        0 => 0,
        1 => 2 * 1024,
        2 => 8 * 1024,
        3 => 32 * 1024,
        4 => 128 * 1024,
        5 => 64 * 1024,
        _ => {
            return Err(CoreError::InvalidHeader(format!(
                "Unknown RAM size code 0x{ram_code:02X}."
            )));
        }
    };
    let checksum = rom[0x134..=0x14C]
        .iter()
        .fold(0u8, |x, &b| x.wrapping_sub(b).wrapping_sub(1));
    Ok(CartridgeHeader {
        title,
        cgb_flag,
        cartridge_type: rom[0x147],
        rom_size: (32 * 1024) << rom_code,
        ram_size,
        header_checksum_ok: checksum == rom[0x14D],
    })
}

impl CartridgeHeader {
    /// Maps the cartridge type byte to a supported controller.
    pub fn mbc_kind(&self) -> CoreResult<MbcKind> {
        let t = self.cartridge_type;
        match t {
            0x00 | 0x08 | 0x09 => Ok(MbcKind::RomOnly),
            0x01..=0x03 => Ok(MbcKind::Mbc1),
            0x05 | 0x06 => Ok(MbcKind::Mbc2),
            0x0F..=0x13 => Ok(MbcKind::Mbc3),
            0x19..=0x1E => Ok(MbcKind::Mbc5),
            0x22 => Ok(MbcKind::Mbc7),
            0xFF => Ok(MbcKind::Huc1),
            _ => Err(CoreError::UnsupportedCartridge(format!(
                "Cartridge type 0x{t:02X} is not supported."
            ))),
        }
    }

    /// Whether the cartridge has an MBC3 real-time clock (types 0x0F, 0x10).
    pub fn has_rtc(&self) -> bool {
        matches!(self.cartridge_type, 0x0F | 0x10)
    }

    /// Whether the cartridge has an MBC5 rumble motor (types 0x1C-0x1E).
    pub fn has_rumble(&self) -> bool {
        matches!(self.cartridge_type, 0x1C..=0x1E)
    }

    /// Whether the cartridge type includes a battery-backed RAM.
    pub fn has_battery(&self) -> bool {
        matches!(
            self.cartridge_type,
            0x03 | 0x06 | 0x09 | 0x0D | 0x0F | 0x10 | 0x13 | 0x1B | 0x1E | 0x22 | 0xFF
        )
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    /// Builds a ROM of `banks` 16 KiB banks with a valid header.
    pub fn make_rom(banks: usize, cart_type: u8, rom_code: u8, ram_code: u8) -> Vec<u8> {
        let mut rom = vec![0u8; banks.max(1) * 0x4000];
        for k in 0..banks {
            rom[0x4000 * k] = k as u8;
            rom[0x4000 * k + 1] = 0xA5;
        }
        rom[0x134..0x139].copy_from_slice(b"TESTS");
        rom[0x147] = cart_type;
        rom[0x148] = rom_code;
        rom[0x149] = ram_code;
        let x = rom[0x134..=0x14C]
            .iter()
            .fold(0u8, |x, &b| x.wrapping_sub(b).wrapping_sub(1));
        rom[0x14D] = x;
        rom
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::make_rom;
    use super::*;

    #[test]
    fn parses_fields() {
        let rom = make_rom(4, 0x03, 1, 3);
        let h = parse(&rom).unwrap();
        assert_eq!(h.title, "TESTS");
        assert_eq!(h.cartridge_type, 3);
        assert_eq!(h.rom_size, 64 * 1024);
        assert_eq!(h.ram_size, 32 * 1024);
        assert!(h.header_checksum_ok);
        assert!(h.has_battery());
        assert_eq!(h.mbc_kind().unwrap(), MbcKind::Mbc1);
    }

    #[test]
    fn bad_checksum_is_flagged() {
        let mut rom = make_rom(2, 0, 0, 0);
        rom[0x14D] ^= 0xFF;
        assert!(!parse(&rom).unwrap().header_checksum_ok);
    }

    fn dbg<T: std::fmt::Debug>(v: T) -> String {
        format!("{v:?}")
    }

    #[test]
    fn too_small_and_bad_codes() {
        assert_eq!(
            dbg(parse(&[0; 0x10])),
            dbg(Err::<CartridgeHeader, _>(CoreError::RomTooSmall {
                expected: 0x150,
                actual: 0x10
            }))
        );
        let err = parse(&make_rom(2, 0, 9, 0)).unwrap_err();
        assert!(matches!(&err, CoreError::InvalidHeader(m) if m == "Unknown ROM size code 0x09."));
        let rom = make_rom(2, 0, 0, 6);
        assert!(matches!(parse(&rom), Err(CoreError::InvalidHeader(_))));
    }

    #[test]
    fn unsupported_types() {
        let msg = |t: u8| match parse(&make_rom(2, t, 0, 0)).unwrap().mbc_kind() {
            Err(CoreError::UnsupportedCartridge(m)) => m,
            _ => String::new(),
        };
        assert_eq!(msg(0x13), "");
        assert_eq!(msg(0x1B), "");
        assert_eq!(msg(0x20), "Cartridge type 0x20 is not supported.");
        let ok = parse(&make_rom(2, 0x06, 0, 0)).unwrap().mbc_kind().unwrap();
        assert_eq!(ok, MbcKind::Mbc2);
        let kind = |t: u8| parse(&make_rom(2, t, 0, 0)).unwrap();
        assert_eq!(kind(0x13).mbc_kind().unwrap(), MbcKind::Mbc3);
        assert_eq!(kind(0x1B).mbc_kind().unwrap(), MbcKind::Mbc5);
        assert!(kind(0x0F).has_rtc() && kind(0x10).has_rtc() && !kind(0x13).has_rtc());
        assert!(kind(0x1C).has_rumble() && kind(0x1E).has_rumble() && !kind(0x1B).has_rumble());
    }
}
