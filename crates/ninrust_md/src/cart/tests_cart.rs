use super::*;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Builds a synthetic ROM with a valid header.
fn make_rom(len: usize, region: &[u8], ram: Option<(u8, u32, u32)>) -> Vec<u8> {
    let mut r = vec![0u8; len];
    for (i, b) in r.iter_mut().enumerate().skip(0x200) {
        *b = (i * 7 + 3) as u8;
    }
    r[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    r[0x120..0x12A].copy_from_slice(b"TEST  GAME");
    r[0x180..0x18E].copy_from_slice(b"GM T-12345-00 ");
    r[0x190..0x193].copy_from_slice(b"J6 ");
    r[0x1F0..0x1F0 + region.len()].copy_from_slice(region);
    if let Some((kind, start, end)) = ram {
        r[0x1B0..0x1B2].copy_from_slice(b"RA");
        r[0x1B2] = kind;
        r[0x1B4..0x1B8].copy_from_slice(&start.to_be_bytes());
        r[0x1B8..0x1BC].copy_from_slice(&end.to_be_bytes());
    }
    r
}

fn regions(field: &[u8]) -> Regions {
    let c = Cartridge::new(&make_rom(0x400, field, None)).unwrap();
    c.region_codes()
}

#[test]
fn header_fields() {
    let c = Cartridge::new(&make_rom(0x400, b"E  ", None)).unwrap();
    let h = c.header();
    assert_eq!(h.domestic_title, "TEST GAME");
    assert_eq!(h.product_code, "GM T-12345-00");
    assert!(h.supports_six_button());
    assert!(c.battery_ram().is_none());
}

#[test]
fn old_region_letters() {
    let r = regions(b"JUE");
    assert!(r.japan && r.usa && r.europe);
    let e = regions(b"E  ");
    assert_eq!(
        e,
        Regions {
            japan: false,
            usa: false,
            europe: true
        }
    );
    let ju = regions(b"JU ");
    assert!(ju.japan && ju.usa && !ju.europe);
}

#[test]
fn new_region_hex() {
    let r = regions(b"4");
    assert_eq!(
        r,
        Regions {
            japan: false,
            usa: true,
            europe: false
        }
    );
    let all = regions(b"F");
    assert!(all.japan && all.usa && all.europe);
    let eu = regions(b"8");
    assert!(eu.europe && !eu.usa && !eu.japan);
    let jp = regions(b"1");
    assert!(jp.japan && !jp.usa && !jp.europe);
}

#[test]
fn smd_matches_binary() {
    let bin = make_rom(0x8000, b"JUE", None);
    let mut smd = vec![0u8; 512];
    smd[8] = 0xAA;
    smd[9] = 0xBB;
    for block in bin.chunks(16384) {
        let mut out = vec![0u8; 16384];
        for i in 0..8192 {
            out[i] = block[2 * i + 1];
            out[8192 + i] = block[2 * i];
        }
        smd.extend_from_slice(&out);
    }
    let a = Cartridge::new(&bin).unwrap();
    let b = Cartridge::new(&smd).unwrap();
    for addr in (0..0x8000u32).step_by(2) {
        assert_eq!(a.read16(addr), b.read16(addr), "addr {addr:#x}");
    }
}

#[test]
fn rom_without_sega_marker_loads() {
    let mut rom = make_rom(0x8000, b"U", None);
    rom[0x100..0x110].copy_from_slice(b"GENESIS         ");
    let c = Cartridge::new(&rom).unwrap();
    assert_eq!(c.header().console, "GENESIS");
    assert_eq!(
        c.read16(0x300),
        u16::from_be_bytes([rom[0x300], rom[0x301]])
    );
    assert!(c.region_codes().usa);
    // All-zero header area (garbage fields): still loads, no region declared.
    let blank = Cartridge::new(&vec![0u8; 0x400]).unwrap();
    assert_eq!(blank.region_codes(), Regions::default());
}

#[test]
fn unmarked_smd_shape_stays_plain() {
    // 512 + 16 KiB looks like SMD, but de-interleaving yields no marker: keep as plain.
    let mut data = vec![0x11u8; 512 + 16384];
    data[0x100..0x110].copy_from_slice(b"NOT A MARKER    ");
    let c = Cartridge::new(&data).unwrap();
    assert_eq!(c.read8(0), 0x11);
    assert_eq!(c.read8(0x100), b'N');
}

#[test]
fn invalid_roms_rejected() {
    assert!(Cartridge::new(&[]).is_err());
    assert!(Cartridge::new(&[0u8; 0x100]).is_err());
    assert!(Cartridge::new(&[0u8; 0x1FF]).is_err());
    let mut big = make_rom(MAX_ROM, b"E", None);
    big.push(0);
    assert!(Cartridge::new(&big).is_err());
}

#[test]
fn rom_mirror_and_read() {
    let rom = make_rom(0x1000, b"E", None);
    let c = Cartridge::new(&rom).unwrap();
    assert_eq!(c.read8(0x300), rom[0x300]);
    assert_eq!(c.read8(0x1300), rom[0x300]);
    assert_eq!(
        c.read16(0x300),
        u16::from_be_bytes([rom[0x300], rom[0x301]])
    );
    let mut c = c;
    c.write8(0x300, 0x55);
    assert_eq!(c.read8(0x300), rom[0x300]);
}

#[test]
fn odd_sram_always_mapped() {
    // Pirates! Gold layout: 2 MiB ROM, SRAM 0x200001-0x203FFF.
    let rom = make_rom(0x20_0000, b"U", Some((0xF8, 0x20_0001, 0x20_3FFF)));
    let mut c = Cartridge::new(&rom).unwrap();
    assert_eq!(c.battery_ram().unwrap().len(), 0x2000);
    c.write8(0x20_0001, 0xAB);
    c.write8(0x20_0003, 0xCD);
    c.write8(0x20_0000, 0x11); // even byte: ignored
    assert_eq!(c.read8(0x20_0001), 0xAB);
    assert_eq!(c.read8(0x20_0003), 0xCD);
    assert_eq!(c.read16(0x20_0000), 0x00AB);
    c.write16(0x20_0004, 0x1234);
    assert_eq!(c.read8(0x20_0005), 0x34);
    assert_eq!(c.battery_ram().unwrap()[..3], [0xAB, 0xCD, 0x34]);
}

#[test]
fn even_and_word_sram() {
    let rom = make_rom(0x10_0000, b"U", Some((0xF0, 0x20_0000, 0x20_00FF)));
    let mut c = Cartridge::new(&rom).unwrap();
    c.write16(0x20_0002, 0xABCD);
    assert_eq!(c.read16(0x20_0002), 0xAB00);
    let rom = make_rom(0x10_0000, b"U", Some((0xE0, 0x20_0000, 0x20_00FF)));
    let mut c = Cartridge::new(&rom).unwrap();
    c.write16(0x20_0002, 0xABCD);
    assert_eq!(c.read16(0x20_0002), 0xABCD);
}

#[test]
fn overlapping_sram_switched() {
    // Duke Nukem 3D layout: 4 MiB ROM, SRAM at 0x200001.
    let rom = make_rom(0x40_0000, b"U", Some((0xF8, 0x20_0001, 0x20_3FFF)));
    let mut c = Cartridge::new(&rom).unwrap();
    let orig = rom[0x20_0001];
    c.write8(0x20_0001, 0x77);
    assert_eq!(c.read8(0x20_0001), orig);
    c.write_sram_control(1);
    assert_eq!(c.read8(0x20_0001), 0);
    c.write8(0x20_0001, 0x77);
    assert_eq!(c.read8(0x20_0001), 0x77);
    // Write protect.
    c.write_sram_control(3);
    c.write8(0x20_0001, 0x99);
    assert_eq!(c.read8(0x20_0001), 0x77);
    // Unmapped again: ROM visible, SRAM content kept.
    c.write_sram_control(0);
    assert_eq!(c.read8(0x20_0001), orig);
    c.write_sram_control(1);
    assert_eq!(c.read8(0x20_0001), 0x77);
}

#[test]
fn battery_dirty_and_reload() {
    let rom = make_rom(0x20_0000, b"U", Some((0xF8, 0x20_0001, 0x20_00FF)));
    let mut c = Cartridge::new(&rom).unwrap();
    assert!(!c.take_dirty());
    c.write8(0x20_0001, 5);
    assert!(c.take_dirty());
    assert!(!c.take_dirty());
    c.write8(0x20_0001, 5); // same value: not dirty
    assert!(!c.take_dirty());
    let saved = c.battery_ram().unwrap().to_vec();
    let mut d = Cartridge::new(&rom).unwrap();
    d.load_battery_ram(&saved);
    assert_eq!(d.read8(0x20_0001), 5);
    assert!(!d.take_dirty());
}

#[test]
fn no_battery_without_bit6() {
    let rom = make_rom(0x20_0000, b"U", Some((0xB8, 0x20_0001, 0x20_00FF)));
    let mut c = Cartridge::new(&rom).unwrap();
    assert!(c.battery_ram().is_none());
    c.write8(0x20_0001, 9);
    assert_eq!(c.read8(0x20_0001), 9);
    assert!(!c.take_dirty());
}

#[test]
fn state_round_trip() {
    let rom = make_rom(0x40_0000, b"U", Some((0xF8, 0x20_0001, 0x20_03FF)));
    let mut c = Cartridge::new(&rom).unwrap();
    c.write_sram_control(1);
    c.write8(0x20_0005, 0x42);
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut d = Cartridge::new(&rom).unwrap();
    d.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(d.sram_control(), 1);
    assert_eq!(d.read8(0x20_0005), 0x42);
    // Mismatched cartridge is rejected.
    let other = make_rom(0x40_0000, b"U", None);
    let mut e = Cartridge::new(&other).unwrap();
    assert!(e.load_state(&mut StateReader::new(&bytes)).is_err());
}
