use super::test_support::ines;
use super::*;

fn cart(mapper: u8, prg: u8, chr: u8, flags6: u8) -> Cartridge {
    Cartridge::new(&ines(mapper, prg, chr, flags6)).expect("valid cartridge")
}

#[test]
fn empty_and_unsupported() {
    assert!(matches!(Cartridge::new(&[]), Err(CoreError::EmptyRom)));
    match Cartridge::new(&ines(200, 1, 1, 0)) {
        Err(e) => assert!(e.to_string().contains("Unsupported mapper")),
        Ok(_) => panic!("must fail"),
    }
}

#[test]
fn nrom_128_mirrors_at_c000() {
    let mut c = cart(0, 1, 1, 0);
    assert_eq!(c.cpu_read(0x8000), Some(0));
    assert_eq!(c.cpu_read(0xC000), Some(0));
    assert_eq!(c.cpu_read(0x5000), None);
}

#[test]
fn trainer_lands_at_7000() {
    let mut rom = ines(0, 1, 1, 0x04);
    let trainer: Vec<u8> = (0..512).map(|i| (i % 251) as u8 | 1).collect();
    for (i, b) in trainer.iter().enumerate() {
        rom.insert(16 + i, *b);
    }
    let mut c = Cartridge::new(&rom).expect("valid");
    assert_eq!(c.cpu_read(0x7000), Some(trainer[0]));
    assert_eq!(c.cpu_read(0x71FF), Some(trainer[511]));
    assert_eq!(c.cpu_read(0x8000), Some(0));
}

#[test]
fn prg_ram_and_dirty_flag() {
    let mut c = cart(0, 1, 1, 0);
    assert!(!c.take_ram_dirty());
    c.cpu_write(0x6005, 0x42);
    assert_eq!(c.cpu_read(0x6005), Some(0x42));
    assert!(c.take_ram_dirty());
    assert!(!c.take_ram_dirty());
}

#[test]
fn battery_ram_requires_battery_and_exact_length() {
    assert!(cart(0, 1, 1, 0).battery_ram().is_none());
    let mut c = cart(0, 1, 1, 0x02);
    assert!(c.has_battery());
    assert_eq!(c.battery_ram().map(<[u8]>::len), Some(0x2000));
    assert!(matches!(
        c.load_battery_ram(&[0; 10]),
        Err(CoreError::StateMismatch(_))
    ));
    c.load_battery_ram(&vec![7; 0x2000]).expect("same length");
    assert_eq!(c.cpu_read(0x6000), Some(7));
}

#[test]
fn state_round_trip_restores_bank_and_chr_ram() {
    let mut c = cart(2, 4, 0, 0);
    c.cpu_write(0x8000, 2);
    c.ppu_write(0x0123, 0x77);
    c.ppu_write(0x2005, 0x55);
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    let bytes = w.into_bytes();

    let mut d = cart(2, 4, 0, 0);
    assert_eq!(d.cpu_read(0x8000), Some(0));
    d.load_state(&mut StateReader::new(&bytes)).expect("loads");
    assert_eq!(d.cpu_read(0x8000), Some(2));
    assert_eq!(d.ppu_read(0x0123, FetchKind::Cpu), 0x77);
    assert_eq!(d.ppu_read(0x2005, FetchKind::Cpu), 0x55);

    let mut bad = StateReader::new(&bytes[..bytes.len() - 3]);
    assert!(d.load_state(&mut bad).is_err());
}

#[test]
fn nametable_mirroring_and_fold() {
    let mut v = cart(0, 1, 1, 1);
    v.ppu_write(0x2000, 1);
    assert_eq!(v.ppu_read(0x2800, FetchKind::Cpu), 1);
    assert_eq!(v.ppu_read(0x2400, FetchKind::Cpu), 0);
    assert_eq!(v.ppu_read(0x3000, FetchKind::Cpu), 1);
    let mut h = cart(0, 1, 1, 0);
    h.ppu_write(0x2000, 2);
    assert_eq!(h.ppu_read(0x2400, FetchKind::Cpu), 2);
    assert_eq!(h.ppu_read(0x2800, FetchKind::Cpu), 0);
    assert_eq!(h.mirroring(), Mirroring::Horizontal);
}
