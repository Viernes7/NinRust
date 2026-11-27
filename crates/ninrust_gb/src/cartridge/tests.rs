use super::header::test_support::make_rom;
use super::*;

fn cart(banks: usize, t: u8, rom_code: u8, ram_code: u8) -> Cartridge {
    Cartridge::new(&make_rom(banks, t, rom_code, ram_code)).unwrap()
}

#[test]
fn empty_rom_rejected() {
    assert!(matches!(Cartridge::new(&[]), Err(CoreError::EmptyRom)));
}

#[test]
fn mbc1_banking() {
    let mut c = cart(128, 0x01, 6, 0);
    assert_eq!(c.read_rom(0x4000), 1);
    c.write_rom(0x2000, 0);
    assert_eq!(c.read_rom(0x4000), 1);
    c.write_rom(0x2000, 5);
    assert_eq!(c.read_rom(0x4000), 5);
    assert_eq!(c.read_rom(0x4001), 0xA5);
    for (bank2, expect) in [(1u8, 0x21u8), (2, 0x41), (3, 0x61)] {
        c.write_rom(0x4000, bank2);
        c.write_rom(0x2000, 0);
        assert_eq!(c.read_rom(0x4000), expect);
    }
    c.write_rom(0x4000, 2);
    c.write_rom(0x2000, 3);
    assert_eq!(c.read_rom(0x4000), 0x43);
    assert_eq!(c.read_rom(0x0000), 0);
    c.write_rom(0x6000, 1);
    assert_eq!(c.read_rom(0x0000), 0x40);
    c.write_rom(0x6000, 0);
    assert_eq!(c.read_rom(0x0000), 0);
}

#[test]
fn mbc1_ram() {
    let mut c = cart(4, 0x03, 1, 3);
    assert_eq!(c.read_ram(0xA000), 0xFF);
    c.write_ram(0xA000, 0x12);
    assert!(!c.take_ram_dirty());
    c.write_rom(0x0000, 0x0A);
    c.write_rom(0x6000, 1);
    for bank in 0..4u8 {
        c.write_rom(0x4000, bank);
        c.write_ram(0xA000, 0x10 + bank);
    }
    for bank in 0..4u8 {
        c.write_rom(0x4000, bank);
        assert_eq!(c.read_ram(0xA000), 0x10 + bank);
    }
    c.write_rom(0x0000, 0x00);
    assert_eq!(c.read_ram(0xA000), 0xFF);
}

#[test]
fn mbc1_mirroring_small_rom() {
    let mut c = cart(16, 0x01, 3, 0);
    c.write_rom(0x2000, 31);
    assert_eq!(c.read_rom(0x4000), 15);
}

#[test]
fn mbc2_behaviour() {
    let mut c = cart(16, 0x06, 3, 0);
    assert_eq!(c.read_ram(0xA000), 0xFF);
    c.write_rom(0x0000, 0x0A);
    c.write_ram(0xA000, 0xAB);
    assert_eq!(c.read_ram(0xA000), 0xFB);
    assert_eq!(c.read_ram(0xA200), 0xFB);
    c.write_rom(0x2100, 0);
    assert_eq!(c.read_rom(0x4000), 1);
    c.write_rom(0x2100, 7);
    assert_eq!(c.read_rom(0x4000), 7);
    c.write_rom(0x2000, 0x00);
    assert_eq!(c.read_ram(0xA000), 0xFF);
    assert_eq!(c.read_rom(0x4000), 7);
    assert!(c.has_battery());
}

#[test]
fn rom_only() {
    let mut c = cart(2, 0x00, 0, 0);
    assert_eq!(c.read_rom(0x4000), 1);
    c.write_rom(0x2000, 9);
    assert_eq!(c.read_rom(0x4000), 1);
    assert_eq!(c.read_ram(0xA000), 0xFF);
    let mut c = cart(2, 0x08, 0, 2);
    c.write_ram(0xA123, 0x77);
    assert_eq!(c.read_ram(0xA123), 0x77);
}

#[test]
fn battery_handling() {
    let mut c = cart(4, 0x03, 1, 2);
    assert!(c.battery_ram().is_some());
    assert!(c.load_battery_ram(&[0; 3]).is_err());
    c.load_battery_ram(&vec![7; 0x2000]).unwrap();
    c.write_rom(0, 0x0A);
    assert_eq!(c.read_ram(0xA000), 7);
    c.write_ram(0xA000, 1);
    assert!(c.take_ram_dirty());
    assert!(!c.take_ram_dirty());
    assert!(cart(4, 0x02, 1, 2).battery_ram().is_none());
}

#[test]
fn state_roundtrip() {
    let mut c = cart(128, 0x03, 6, 3);
    c.write_rom(0x0000, 0x0A);
    c.write_rom(0x2000, 9);
    c.write_ram(0xA010, 0x5A);
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    let bytes = w.into_bytes();
    c.write_rom(0x2000, 2);
    c.write_rom(0x0000, 0);
    c.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(c.read_rom(0x4000), 9);
    assert_eq!(c.read_ram(0xA010), 0x5A);
    assert!(
        c.load_state(&mut StateReader::new(&bytes[..bytes.len() - 5]))
            .is_err()
    );
}

#[test]
fn minimal_rom_never_panics() {
    for t in [0x00u8, 0x01, 0x03, 0x06, 0x09] {
        let mut rom = make_rom(1, t, 0, 2);
        rom.truncate(0x150);
        let mut c = Cartridge::new(&rom).unwrap();
        for a in 0..=0xFFFFu16 {
            c.write_rom(a & 0x7FFF, 0xFF);
            match a {
                0x0000..=0x7FFF => {
                    let _ = c.read_rom(a);
                }
                0xA000..=0xBFFF => {
                    c.write_ram(a, 1);
                    let _ = c.read_ram(a);
                }
                _ => {}
            }
        }
    }
}
