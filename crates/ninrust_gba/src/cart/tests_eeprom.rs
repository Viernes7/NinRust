use super::*;

const ADDR: u32 = 0x0D00_0000;

fn send(c: &mut Cartridge, bits: &[u16]) {
    c.eeprom_transfer_len(bits.len() as u32);
    for &b in bits {
        c.eeprom_write16(ADDR, b);
    }
}

fn request(kind: u16, abits: u32, block: u32, data: Option<u64>) -> Vec<u16> {
    let mut v = vec![1, kind];
    for i in (0..abits).rev() {
        v.push(((block >> i) & 1) as u16);
    }
    if let Some(d) = data {
        for i in (0..64).rev() {
            v.push(((d >> i) & 1) as u16);
        }
    }
    v.push(0);
    v
}

fn read_block(c: &mut Cartridge) -> u64 {
    c.eeprom_transfer_len(68);
    let junk: u16 = (0..4).map(|_| c.eeprom_read16(ADDR)).sum();
    assert_eq!(junk, 0);
    (0..64).fold(0u64, |a, _| (a << 1) | u64::from(c.eeprom_read16(ADDR) & 1))
}

fn roundtrip(abits: u32, size: usize) {
    let mut c = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Eeprom).expect("rom");
    let data = 0x0123_4567_89AB_CDEF_u64;
    send(&mut c, &request(0, abits, 5, Some(data)));
    assert!(c.take_dirty());
    assert_eq!(c.eeprom_read16(ADDR), 1); // ready
    send(&mut c, &request(1, abits, 5, None));
    assert_eq!(read_block(&mut c), data);
    assert_eq!(c.eeprom_read16(ADDR), 1);
    assert_eq!(c.battery_ram().map(<[u8]>::len), Some(size));
    assert_eq!(&c.battery_ram().expect("ram")[40..48], &data.to_be_bytes());
    send(&mut c, &request(1, abits, 6, None));
    assert_eq!(read_block(&mut c), u64::MAX);
}

#[test]
fn write_then_read_512() {
    roundtrip(6, 512);
}

#[test]
fn write_then_read_8k() {
    roundtrip(14, 8192);
}

#[test]
fn size_detection_from_hints() {
    for (len, size) in [(9, 512), (73, 512), (17, 8192), (81, 8192)] {
        let mut c = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Eeprom).expect("rom");
        c.eeprom_transfer_len(len);
        assert_eq!(c.battery_ram().map(<[u8]>::len), Some(size));
    }
    // Unknown at first raw access: 8 KiB.
    let mut c = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Eeprom).expect("rom");
    c.eeprom_write16(ADDR, 0);
    assert_eq!(c.battery_ram().map(<[u8]>::len), Some(8192));
}

#[test]
fn load_fixes_size_and_addresses() {
    let mut c = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Eeprom).expect("rom");
    c.load_battery_ram(&[0xAA; 512]).expect("512");
    c.eeprom_transfer_len(17); // ignored: size already known
    assert_eq!(c.battery_ram().map(<[u8]>::len), Some(512));
    assert!(c.load_battery_ram(&[0; 100]).is_err());
    assert!(c.is_eeprom_addr(0x0D00_0000));
    assert!(!c.is_eeprom_addr(0x0C00_0000));
    let big =
        Cartridge::with_save_kind(&vec![0; 16 * 1024 * 1024 + 2], SaveKind::Eeprom).expect("rom");
    assert!(!big.is_eeprom_addr(0x0D00_0000));
    assert!(big.is_eeprom_addr(0x0DFF_FF00));
}

#[test]
fn state_round_trip_mid_read() {
    let mut c = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Eeprom).expect("rom");
    send(&mut c, &request(0, 6, 2, Some(0xF0F0_F0F0_0F0F_0F0F)));
    send(&mut c, &request(1, 6, 2, None));
    for _ in 0..10 {
        c.eeprom_read16(ADDR);
    }
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut d = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Eeprom).expect("rom");
    d.load_state(&mut StateReader::new(&bytes)).expect("loads");
    for _ in 0..58 {
        assert_eq!(c.eeprom_read16(ADDR), d.eeprom_read16(ADDR));
    }
    assert_eq!(d.battery_ram().map(<[u8]>::len), Some(512));
}
