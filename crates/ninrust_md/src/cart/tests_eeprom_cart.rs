//! EEPROM detection, bus routing, battery path and save state at cartridge level.

use super::eeprom_db::{self, Chip, SEGA};
use super::*;
use ninrust_core::state_format::{StateReader, StateWriter};

/// ROM of `len` bytes with `product` at 0x180 and an optional RAM declaration.
fn rom(len: usize, product: &[u8], ram: Option<(u8, u32, u32)>) -> Vec<u8> {
    let mut r = vec![0u8; len];
    for (i, b) in r.iter_mut().enumerate().skip(0x200) {
        *b = (i * 5 + 1) as u8;
    }
    r[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    r[0x180..0x180 + product.len()].copy_from_slice(product);
    if let Some((kind, start, end)) = ram {
        r[0x1B0..0x1B2].copy_from_slice(b"RA");
        r[0x1B2] = kind;
        r[0x1B4..0x1B8].copy_from_slice(&start.to_be_bytes());
        r[0x1B8..0x1BC].copy_from_slice(&end.to_be_bytes());
    }
    r
}

/// Drives SDA/SCL through byte writes at `$200001` (Sega board).
struct Pins<'a>(&'a mut Cartridge);

impl Pins<'_> {
    fn set(&mut self, sda: bool, scl: bool) {
        self.0.write8(0x20_0001, u8::from(sda) | u8::from(scl) << 1);
    }
    fn sda(&self) -> bool {
        self.0.read8(0x20_0001) & 1 != 0
    }
    fn start(&mut self) {
        self.set(true, false);
        self.set(true, true);
        self.set(false, true);
        self.set(false, false);
    }
    fn stop(&mut self) {
        self.set(false, false);
        self.set(false, true);
        self.set(true, true);
    }
    fn bit(&mut self, b: bool) -> bool {
        self.set(b, false);
        self.set(b, true);
        let seen = self.sda();
        self.set(b, false);
        seen
    }
    fn send(&mut self, byte: u8) -> bool {
        for i in (0..8).rev() {
            self.bit(byte >> i & 1 != 0);
        }
        !self.bit(true)
    }
}

fn evander() -> Cartridge {
    let r = rom(
        0x8_0000,
        b"GM MK-1215 -00",
        Some((0xE8, 0x20_0001, 0x20_0001)),
    );
    Cartridge::new(&r).unwrap()
}

#[test]
fn detects_by_product_table() {
    let c = evander();
    let e = c.eeprom().expect("MK-1215 has an EEPROM");
    assert_eq!(e.chip(), Chip::X24C01);
    assert_eq!(e.layout(), SEGA);
    assert!(c.battery_ram().is_some_and(|d| d.len() == 128));
    // Table beats a header that says SRAM.
    let r = rom(
        0x8_0000,
        b"GM MK-1215 -00",
        Some((0xF8, 0x20_0001, 0x20_3FFF)),
    );
    let c = Cartridge::new(&r).unwrap();
    assert!(c.eeprom().is_some());
    assert!(c.battery_ram().is_some_and(|d| d.len() == 128));
}

#[test]
fn table_lookup_matches_whole_codes_only() {
    assert!(eeprom_db::lookup("GM T-081326-00").is_some());
    assert_eq!(
        eeprom_db::lookup("GM T-81033 -00").map(|(c, _)| c),
        Some(Chip::C24C02)
    );
    assert_eq!(
        eeprom_db::lookup("GM T-120106-00").map(|(c, _)| c),
        Some(Chip::C24C08)
    );
    assert!(eeprom_db::lookup("GM T-120460-00").is_none());
    assert!(eeprom_db::lookup("GM MK-12156-00").is_none());
    assert!(eeprom_db::lookup("GM 00001211-00").is_some());
}

#[test]
fn detects_by_header_kind() {
    // Unknown product code, kind 0xE8 (0xE8 & 0x18 == 0x08): X24C01, Sega board.
    let r = rom(
        0x8_0000,
        b"GM T-99999-00 ",
        Some((0xE8, 0x20_0001, 0x20_0001)),
    );
    let c = Cartridge::new(&r).unwrap();
    let e = c.eeprom().expect("header kind 0xE8 means EEPROM");
    assert_eq!((e.chip(), e.layout()), (Chip::X24C01, SEGA));
}

#[test]
fn non_eeprom_roms_are_unaffected() {
    let plain = Cartridge::new(&rom(0x8_0000, b"GM T-99999-00 ", None)).unwrap();
    assert!(plain.eeprom().is_none() && plain.battery_ram().is_none());
    let mut c = plain.clone();
    let before = c.read8(0x20_0001);
    c.write8(0x20_0001, 0x03);
    assert_eq!(c.read8(0x20_0001), before);
    // SRAM cartridge (0xF8 = battery, odd bytes) keeps working.
    let r = rom(
        0x8_0000,
        b"GM T-99999-00 ",
        Some((0xF8, 0x20_0001, 0x20_3FFF)),
    );
    let mut c = Cartridge::new(&r).unwrap();
    assert!(c.eeprom().is_none());
    c.write_sram_control(1);
    c.write8(0x20_0001, 0x42);
    assert_eq!(c.read8(0x20_0001), 0x42);
    assert!(c.take_dirty());
}

#[test]
fn eeprom_pins_win_over_rom_and_other_addresses_stay_rom() {
    let r = rom(0x8_0000, b"GM MK-1215 -00", None);
    let mut c = Cartridge::new(&r).unwrap();
    assert!(c.eeprom().is_some());
    // Idle line reads 1 in bit 0, the other bits read 0 (not the ROM mirror).
    assert_eq!(c.read8(0x20_0001), 1);
    // The even byte and ROM space are untouched.
    assert_eq!(c.read8(0x20_0000), r[0]); // power-of-two ROM mirror
    assert_eq!(c.read8(0x1_0000), r[0x1_0000]);
    c.write8(0x20_0000, 0x03); // even byte: ignored
    assert_eq!(c.read8(0x20_0001), 1);
}

#[test]
fn word_access_reaches_the_pins() {
    let mut c = evander();
    c.write16(0x20_0000, 0x0002); // SDA = 0, SCL = 1 on the odd byte
    assert_eq!(c.read16(0x20_0000) & 1, 0);
    c.write16(0x20_0000, 0x0003);
    assert_eq!(c.read16(0x20_0000) & 1, 1);
}

#[test]
fn battery_round_trip_through_the_bus() {
    let mut c = evander();
    {
        let mut p = Pins(&mut c);
        p.start();
        assert!(p.send(0x08 << 1));
        assert!(p.send(0x3C));
        p.stop();
    }
    assert!(c.take_dirty());
    assert!(!c.take_dirty());
    let saved = c.battery_ram().map(<[u8]>::to_vec).unwrap();
    assert_eq!((saved.len(), saved[8]), (128, 0x3C));
    let mut fresh = evander();
    fresh.load_battery_ram(&saved);
    assert_eq!(fresh.battery_ram(), Some(saved.as_slice()));
    assert!(!fresh.take_dirty());
}

#[test]
fn cartridge_state_round_trip() {
    let mut c = evander();
    {
        let mut p = Pins(&mut c);
        p.start();
        assert!(p.send(0x01 << 1));
        assert!(p.send(0x6E));
    }
    let mut w = StateWriter::new();
    c.save_eeprom_state(&mut w);
    let bytes = w.into_bytes();
    let mut c2 = evander();
    c2.load_eeprom_state(&mut StateReader::new(&bytes)).unwrap();
    Pins(&mut c2).stop();
    assert_eq!(c2.battery_ram().map(|d| d[1]), Some(0x6E));
    // A cartridge without EEPROM writes one flag and rejects an EEPROM block.
    let mut plain = Cartridge::new(&rom(0x8_0000, b"GM T-99999-00 ", None)).unwrap();
    let mut w = StateWriter::new();
    plain.save_eeprom_state(&mut w);
    assert_eq!(w.into_bytes(), vec![0]);
    assert!(
        plain
            .load_eeprom_state(&mut StateReader::new(&bytes))
            .is_err()
    );
    plain
        .load_eeprom_state(&mut StateReader::new(&[0]))
        .unwrap();
}

#[test]
fn codemasters_board_writes_even_and_reads_odd() {
    let r = rom(0x10_0000, b"GM T-120106-50", None);
    let mut c = Cartridge::new(&r).unwrap();
    assert_eq!(c.eeprom().map(|e| e.chip()), Some(Chip::C24C08));
    assert_eq!(c.read8(0x38_0001), 0x80); // idle: SDA high in bit 7
    c.write8(0x30_0000, 0x02); // SDA = 0, SCL = 1
    assert_eq!(c.read8(0x38_0001), 0);
    c.write8(0x30_0001, 0x03); // odd write address is not wired
    assert_eq!(c.read8(0x38_0001), 0);
    // Reads of the even byte are plain ROM.
    assert_eq!(c.read8(0x38_0000), r[0x8_0000]);
}

#[test]
fn ea_board_uses_bits_7_and_6_of_the_odd_byte() {
    let mut c = Cartridge::new(&rom(0x8_0000, b"GM T-50176 -00", None)).unwrap();
    assert_eq!(c.eeprom().map(|e| e.chip()), Some(Chip::X24C01));
    assert_eq!(c.read8(0x20_0001), 0x80);
    c.write8(0x20_0001, 0x40); // SCL = 1, SDA = 0
    assert_eq!(c.read8(0x20_0001), 0);
    c.write8(0x20_0001, 0xC0);
    assert_eq!(c.read8(0x20_0001), 0x80);
}
