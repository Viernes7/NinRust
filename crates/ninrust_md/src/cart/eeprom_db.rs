//! Serial EEPROM chips and board wiring, selected by product code or header kind.
//!
//! Sources (see `.claude/docs/f8b/2_eeprom.md` section 3.2): Genesis Plus GX
//! `eeprom_i2c.c` and BlastEm `rom.db`. Only games on which both agree are listed;
//! games with conflicting chip or pin data (NBA Jam TE, NFL Quarterback Club, Micro
//! Machines 2, Rockman Mega World) and chips of 24C32 and above are left out. Bill
//! Walsh College Football (T-50606) is also left out: its real header declares 8 KiB of
//! SRAM, which contradicts the EEPROM entry.

use super::header::MdHeader;

/// Supported serial EEPROM chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    /// Xicor X24C01: 128 bytes, 7-bit word address in the first byte (mode 1).
    X24C01,
    /// 24C02: 256 bytes (mode 2).
    C24C02,
    /// 24C04: 512 bytes (mode 2).
    C24C04,
    /// 24C08: 1 KiB (mode 2).
    C24C08,
    /// 24C16: 2 KiB (mode 2).
    C24C16,
}

impl Chip {
    /// Array size in bytes.
    pub fn size(self) -> usize {
        match self {
            Chip::X24C01 => 128,
            Chip::C24C02 => 256,
            Chip::C24C04 => 512,
            Chip::C24C08 => 1024,
            Chip::C24C16 => 2048,
        }
    }

    /// Write page size in bytes (decision B6).
    pub fn page(self) -> usize {
        match self {
            Chip::X24C01 => 4,
            Chip::C24C02 => 8,
            _ => 16,
        }
    }

    /// True for the X24C01 protocol (no device byte).
    pub fn is_mode1(self) -> bool {
        self == Chip::X24C01
    }

    /// Block-select bits of the device byte that extend the word address (mode 2).
    pub fn block_mask(self) -> u8 {
        match self {
            Chip::C24C04 => 1,
            Chip::C24C08 => 3,
            Chip::C24C16 => 7,
            _ => 0,
        }
    }
}

/// Where the 68000 sees the I2C pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// First and last byte address that drives SDA/SCL.
    pub write: (u32, u32),
    /// First and last byte address that returns SDA.
    pub read: (u32, u32),
    /// True when writes use odd byte addresses (the low byte of a word).
    pub write_odd: bool,
    /// True when reads use odd byte addresses.
    pub read_odd: bool,
    /// Bit written to SDA.
    pub sda_in: u8,
    /// Bit read as SDA.
    pub sda_out: u8,
    /// Bit written to SCL.
    pub scl: u8,
}

/// Sega board: SDA in/out `$200001` bit 0, SCL bit 1 (all pins on the odd byte).
pub const SEGA: Layout = Layout {
    write: (0x20_0000, 0x3F_FFFF),
    read: (0x20_0000, 0x3F_FFFF),
    write_odd: true,
    read_odd: true,
    sda_in: 0,
    sda_out: 0,
    scl: 1,
};

/// Electronic Arts board: SDA `$200001` bit 7, SCL bit 6 (odd byte; confirmed by the
/// probing traffic of Rings of Power, NHLPA Hockey 93 and John Madden Football '93).
const EA: Layout = Layout {
    write: (0x20_0000, 0x3F_FFFF),
    read: (0x20_0000, 0x3F_FFFF),
    write_odd: true,
    read_odd: true,
    sda_in: 7,
    sda_out: 7,
    scl: 6,
};

/// Acclaim 16 Mbit board: SDA write bit 0, SCL bit 1, SDA read bit 1 at `$200001`.
const ACCLAIM: Layout = Layout {
    write: (0x20_0000, 0x3F_FFFF),
    read: (0x20_0000, 0x3F_FFFF),
    write_odd: true,
    read_odd: true,
    sda_in: 0,
    sda_out: 1,
    scl: 1,
};

/// Codemasters board: SDA write `$300000` bit 0, SCL bit 1 (even byte), SDA read
/// `$380001` bit 7 (odd byte), as seen in Brian Lara Cricket's traffic.
const CODEMASTERS: Layout = Layout {
    write: (0x30_0000, 0x37_FFFF),
    read: (0x38_0000, 0x3F_FFFF),
    write_odd: false,
    read_odd: true,
    sda_in: 0,
    sda_out: 7,
    scl: 1,
};

/// Product code (header 0x180 without the "GM " prefix and revision), chip and board.
const TABLE: [(&str, Chip, Layout); 17] = [
    ("MK-1215", Chip::X24C01, SEGA), // Evander Holyfield's Real Deal Boxing
    ("G-4060", Chip::X24C01, SEGA),  // Wonder Boy in Monster World
    ("T-12046", Chip::X24C01, SEGA), // Mega Man: The Wily Wars
    ("MK-1228", Chip::X24C01, SEGA), // Greatest Heavyweights of the Ring (U/E)
    ("G-5538", Chip::X24C01, SEGA),  // Greatest Heavyweights of the Ring (J)
    ("PR-1993", Chip::X24C01, SEGA), // Greatest Heavyweights (prototype)
    ("00001211", Chip::X24C01, SEGA), // Sports Talk Baseball
    ("00004076", Chip::X24C01, SEGA), // Honoo no Toukyuuji Dodge Danpei
    ("G-4524", Chip::X24C01, SEGA),  // Ninja Burai Densetsu
    ("00054503", Chip::X24C01, SEGA), // Game Toshokan
    ("T-50176", Chip::X24C01, EA),   // Rings of Power
    ("T-50396", Chip::X24C01, EA),   // NHLPA Hockey '93
    ("T-50446", Chip::X24C01, EA),   // John Madden Football '93
    ("T-50516", Chip::X24C01, EA),   // John Madden Football '93 Championship Edition
    ("T-81033", Chip::C24C02, ACCLAIM), // NBA Jam (J)
    ("T-081326", Chip::C24C02, ACCLAIM), // NBA Jam (UE)
    ("T-120106", Chip::C24C08, CODEMASTERS), // Brian Lara Cricket
];

/// True when `code` occurs in `field` delimited by non-alphanumeric characters.
fn has_code(field: &str, code: &str) -> bool {
    field.match_indices(code).any(|(i, _)| {
        let before = field[..i].chars().next_back();
        let after = field[i + code.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric())
            && !after.is_some_and(|c| c.is_ascii_alphanumeric())
    })
}

/// Looks up a product code (the header text at 0x180).
pub fn lookup(product_code: &str) -> Option<(Chip, Layout)> {
    TABLE
        .iter()
        .find(|(code, _, _)| has_code(product_code, code))
        .map(|&(_, chip, layout)| (chip, layout))
}

/// Chooses the EEPROM of a cartridge: the product table first (decision B3), then a
/// header RAM kind with `kind & 0x18 == 0x08` (e.g. `0xE8`), which means an X24C01 on
/// the Sega board.
pub fn detect(header: &MdHeader) -> Option<(Chip, Layout)> {
    lookup(&header.product_code).or_else(|| {
        header
            .ram
            .filter(|r| r.kind & 0x18 == 0x08)
            .map(|_| (Chip::X24C01, SEGA))
    })
}
