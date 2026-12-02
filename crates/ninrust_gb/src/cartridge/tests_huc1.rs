use super::header::test_support::make_rom;
use super::*;

fn cart() -> Cartridge {
    // 32 banks, ram code 3 = 32 KiB.
    Cartridge::new(&make_rom(32, 0xFF, 4, 3)).unwrap()
}

#[test]
fn header_maps_to_huc1() {
    let c = cart();
    assert_eq!(c.header().mbc_kind().unwrap(), MbcKind::Huc1);
    assert!(c.has_battery());
    assert_eq!(c.battery_ram().map(<[u8]>::len), Some(0x8000));
}

#[test]
fn rom_banking() {
    let mut c = cart();
    assert_eq!(c.read_rom(0x4000), 1);
    c.write_rom(0x2000, 0x05);
    assert_eq!(c.read_rom(0x4000), 5);
    c.write_rom(0x2000, 0);
    assert_eq!(c.read_rom(0x4000), 1);
}

#[test]
fn ram_banks_work_without_enable() {
    let mut c = cart();
    for b in 0..4u8 {
        c.write_rom(0x4000, b);
        c.write_ram(0xA000, 0x10 + b);
    }
    for b in 0..4u8 {
        c.write_rom(0x4000, b);
        assert_eq!(c.read_ram(0xA000), 0x10 + b);
    }
    assert!(c.take_ram_dirty());
}

#[test]
fn infrared_mode_hides_ram() {
    let mut c = cart();
    c.write_ram(0xA000, 0x42);
    c.write_rom(0x0000, 0x0E);
    assert_eq!(c.read_ram(0xA000), 0xC0);
    c.write_ram(0xA000, 0x01);
    c.write_rom(0x0000, 0x0A);
    assert_eq!(c.read_ram(0xA000), 0x42);
}

#[test]
fn state_round_trip() {
    let mut c = cart();
    c.write_rom(0x2000, 7);
    c.write_rom(0x4000, 2);
    c.write_ram(0xA000, 0x99);
    c.write_rom(0x0000, 0x0E);
    c.write_ram(0xA000, 1);
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut d = cart();
    d.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(d.mbc, c.mbc);
    assert_eq!(d.read_rom(0x4000), 7);
    assert_eq!(d.read_ram(0xA000), 0xC0);
    d.write_rom(0x0000, 0x0A);
    assert_eq!(d.read_ram(0xA000), 0x99);
}
