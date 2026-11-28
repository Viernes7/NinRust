use super::*;

fn rom_with(sig: &[u8], at: usize) -> Vec<u8> {
    let mut r = vec![0u8; 0x400];
    r[at..at + sig.len()].copy_from_slice(sig);
    r
}

fn flash_cmd(c: &mut Cartridge, cmd: u8) {
    c.save_write8(0x0E00_5555, 0xAA);
    c.save_write8(0x0E00_2AAA, 0x55);
    c.save_write8(0x0E00_5555, cmd);
}

#[test]
fn rom_size_limits() {
    assert!(matches!(Cartridge::new(&[]), Err(CoreError::EmptyRom)));
    assert!(Cartridge::new(&[0; 100]).is_err());
    assert!(Cartridge::new(&vec![0; 32 * 1024 * 1024 + 2]).is_err());
    let c = Cartridge::new(&[0; 193]).expect("odd size is padded");
    assert_eq!(c.rom_size(), 194);
}

#[test]
fn open_bus_and_mirroring() {
    let mut rom = vec![0u8; 0x100];
    rom[0x10..0x14].copy_from_slice(&[0x11, 0x22, 0x33, 0x44]);
    let c = Cartridge::new(&rom).expect("rom");
    assert_eq!(c.read_rom32(0x0800_0010), 0x4433_2211);
    assert_eq!(c.read_rom16(0x0A00_0012), 0x4433);
    assert_eq!(c.read_rom8(0x0C00_0011), 0x22);
    assert_eq!(c.read_rom16(0x0800_0100), 0x0080);
    assert_eq!(c.read_rom8(0x0800_0101), 0x00);
    assert_eq!(c.read_rom8(0x0800_0100), 0x80);
    assert_eq!(c.read_rom32(0x0800_0200), 0x0101_0100);
}

#[test]
fn header_fields() {
    let mut rom = vec![0u8; 0x100];
    rom[0xA0..0xA4].copy_from_slice(b"TEST");
    rom[0xAC..0xB0].copy_from_slice(b"ABCD");
    let c = Cartridge::new(&rom).expect("rom");
    assert_eq!(c.title(), "TEST");
    assert_eq!(c.game_code(), "ABCD");
}

#[test]
fn detection_strings() {
    let cases: [(&[u8], SaveKind); 7] = [
        (b"EEPROM_V124", SaveKind::Eeprom),
        (b"SRAM_V113", SaveKind::Sram),
        (b"SRAM_F_V102", SaveKind::Sram),
        (b"FLASH_V126", SaveKind::Flash64),
        (b"FLASH512_V131", SaveKind::Flash64),
        (b"FLASH1M_V103", SaveKind::Flash128),
        (b"nothing here", SaveKind::None),
    ];
    for (sig, kind) in cases {
        assert_eq!(
            Cartridge::new(&rom_with(sig, 0x200))
                .expect("rom")
                .save_kind(),
            kind
        );
    }
    // Unaligned occurrences are ignored.
    assert_eq!(
        Cartridge::new(&rom_with(b"SRAM_V113", 0x201))
            .expect("rom")
            .save_kind(),
        SaveKind::None
    );
    let o = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Flash128).expect("rom");
    assert_eq!(o.save_kind(), SaveKind::Flash128);
}

#[test]
fn sram_read_write_and_none() {
    let mut c = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Sram).expect("rom");
    assert_eq!(c.save_read8(0x0E00_0000), 0xFF);
    c.save_write8(0x0E00_0005, 0x42);
    assert_eq!(c.save_read8(0x0E00_8005), 0x42);
    assert_eq!(c.battery_ram().map(<[u8]>::len), Some(SRAM_SIZE));
    let mut n = Cartridge::with_save_kind(&[0; 0x100], SaveKind::None).expect("rom");
    n.save_write8(0x0E00_0000, 1);
    assert_eq!(n.save_read8(0x0E00_0000), 0xFF);
    assert!(n.battery_ram().is_none());
    assert!(!n.take_dirty());
}

#[test]
fn flash_id_mode() {
    let mut c = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Flash64).expect("rom");
    flash_cmd(&mut c, 0x90);
    assert_eq!(
        (c.save_read8(0x0E00_0000), c.save_read8(0x0E00_0001)),
        (0x32, 0x1B)
    );
    flash_cmd(&mut c, 0xF0);
    assert_eq!(c.save_read8(0x0E00_0000), 0xFF);
    let mut b = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Flash128).expect("rom");
    flash_cmd(&mut b, 0x90);
    assert_eq!(
        (b.save_read8(0x0E00_0000), b.save_read8(0x0E00_0001)),
        (0x62, 0x13)
    );
}

#[test]
fn flash_program_and_erase() {
    let mut c = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Flash64).expect("rom");
    flash_cmd(&mut c, 0xA0);
    c.save_write8(0x0E00_1234, 0x5A);
    c.save_write8(0x0E00_3000, 0x11); // plain write without command: ignored
    assert_eq!(c.save_read8(0x0E00_1234), 0x5A);
    assert_eq!(c.save_read8(0x0E00_3000), 0xFF);
    flash_cmd(&mut c, 0xA0);
    c.save_write8(0x0E00_2000, 0x77);
    // Sector erase of 0x1000..0x1FFF only.
    flash_cmd(&mut c, 0x80);
    c.save_write8(0x0E00_5555, 0xAA);
    c.save_write8(0x0E00_2AAA, 0x55);
    c.save_write8(0x0E00_1000, 0x30);
    assert_eq!(c.save_read8(0x0E00_1234), 0xFF);
    assert_eq!(c.save_read8(0x0E00_2000), 0x77);
    // Chip erase.
    flash_cmd(&mut c, 0x80);
    flash_cmd(&mut c, 0x10);
    assert_eq!(c.save_read8(0x0E00_2000), 0xFF);
}

#[test]
fn flash_bank_switch_and_junk_reset() {
    let mut c = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Flash128).expect("rom");
    flash_cmd(&mut c, 0xB0);
    c.save_write8(0x0E00_0000, 1);
    flash_cmd(&mut c, 0xA0);
    c.save_write8(0x0E00_0010, 0x99);
    flash_cmd(&mut c, 0xB0);
    c.save_write8(0x0E00_0000, 0);
    assert_eq!(c.save_read8(0x0E00_0010), 0xFF);
    flash_cmd(&mut c, 0xB0);
    c.save_write8(0x0E00_0000, 1);
    assert_eq!(c.save_read8(0x0E00_0010), 0x99);
    // Junk in the middle of a prefix resets the machine.
    c.save_write8(0x0E00_5555, 0xAA);
    c.save_write8(0x0E00_2AAA, 0x12);
    c.save_write8(0x0E00_5555, 0x90);
    assert_eq!(c.save_read8(0x0E00_0000), 0xFF);
}

#[test]
fn battery_dirty_and_state_round_trip() {
    let mut c = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Flash64).expect("rom");
    assert!(!c.take_dirty());
    flash_cmd(&mut c, 0xA0);
    c.save_write8(0x0E00_0020, 0x12);
    assert!(c.take_dirty());
    assert!(!c.take_dirty());
    flash_cmd(&mut c, 0x90);
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut d = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Flash64).expect("rom");
    d.load_state(&mut StateReader::new(&bytes)).expect("loads");
    assert_eq!(d.battery_ram(), c.battery_ram());
    assert_eq!(d.save_read8(0x0E00_0000), 0x32);
    let mut s = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Sram).expect("rom");
    assert!(s.load_state(&mut StateReader::new(&bytes)).is_err());
    assert!(d.load_state(&mut StateReader::new(&bytes[..10])).is_err());

    let img = c.battery_ram().expect("ram").to_vec();
    let mut e = Cartridge::with_save_kind(&[0; 0x100], SaveKind::Flash64).expect("rom");
    e.load_battery_ram(&img).expect("same size");
    assert_eq!(e.save_read8(0x0E00_0020), 0x12);
    assert!(e.load_battery_ram(&img[..100]).is_err());
}
