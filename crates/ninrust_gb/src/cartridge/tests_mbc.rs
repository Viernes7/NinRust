use super::header::test_support::make_rom;
use super::*;
use crate::mbc::rtc::TICKS_PER_SECOND;

fn cart(banks: usize, t: u8, rom_code: u8, ram_code: u8) -> Cartridge {
    Cartridge::new(&make_rom(banks, t, rom_code, ram_code)).unwrap()
}

fn tick(c: &mut Cartridge, n: u64) {
    for _ in 0..n {
        c.tick_rtc();
    }
}

/// Selects RTC register `reg` (0-4), enables access and latches the clock.
fn latch(c: &mut Cartridge) {
    c.write_rom(0x6000, 0);
    c.write_rom(0x6000, 1);
}

fn read_reg(c: &mut Cartridge, reg: u8) -> u8 {
    c.write_rom(0x4000, 0x08 + reg);
    c.read_ram(0xA000)
}

fn write_reg(c: &mut Cartridge, reg: u8, v: u8) {
    c.write_rom(0x4000, 0x08 + reg);
    c.write_ram(0xA000, v);
}

#[test]
fn mbc5_rom_banking() {
    let mut c = cart(512, 0x19, 8, 0);
    assert_eq!(c.read_rom(0x4000), 1);
    c.write_rom(0x2000, 0);
    assert_eq!(c.read_rom(0x4000), 0, "bank 0 is selectable");
    c.write_rom(0x2000, 0x45);
    assert_eq!(c.read_rom(0x4000), 0x45);
    assert_eq!(c.read_rom(0x0000), 0);
    c.write_rom(0x3000, 1);
    assert_eq!(c.read_rom(0x4000), 0x45, "bank 0x145 low byte");
    c.write_rom(0x2000, 0x00);
    assert_eq!(c.read_rom(0x4000), 0, "bank 0x100 low byte");
    c.write_rom(0x2000, 0xFF);
    assert_eq!(c.read_rom(0x4000), 0xFF);
    c.write_rom(0x3000, 0);
    assert_eq!(c.read_rom(0x4000), 0xFF);
}

#[test]
fn mbc5_ram_banks_and_enable() {
    let mut c = cart(64, 0x1B, 5, 4);
    assert_eq!(c.read_ram(0xA000), 0xFF);
    c.write_rom(0x0000, 0x0A);
    for bank in 0..16u8 {
        c.write_rom(0x4000, bank);
        c.write_ram(0xA000, bank + 0x10);
    }
    for bank in 0..16u8 {
        c.write_rom(0x4000, bank);
        assert_eq!(c.read_ram(0xA000), bank + 0x10);
    }
    c.write_rom(0x0000, 0x1A);
    assert_eq!(c.read_ram(0xA000), 0xFF, "only 0x0A enables");
    c.write_rom(0x0000, 0x0A);
    assert_eq!(c.read_ram(0xA000), 0x1F);
    c.write_rom(0x0000, 0x00);
    c.write_ram(0xA000, 0x77);
    c.write_rom(0x0000, 0x0A);
    assert_eq!(c.read_ram(0xA000), 0x1F);
}

#[test]
fn mbc5_rumble_masks_motor_bit() {
    let mut c = cart(64, 0x1C, 5, 4);
    assert!(c.header().has_rumble());
    c.write_rom(0x0000, 0x0A);
    c.write_rom(0x4000, 0x02);
    c.write_ram(0xA000, 0x42);
    c.write_rom(0x4000, 0x0A);
    assert_eq!(c.read_ram(0xA000), 0x42, "bit 3 is the motor, ignored");
}

#[test]
fn mbc5_battery_ram_8k() {
    let mut c = cart(64, 0x1B, 5, 2);
    assert!(c.has_battery());
    assert_eq!(c.battery_ram().map(<[u8]>::len), Some(8192));
    assert!(c.load_battery_ram(&[7; 8192]).is_ok());
    assert!(c.load_battery_ram(&[7; 100]).is_err());
}

#[test]
fn mbc3_rom_and_ram_banks() {
    let mut c = cart(128, 0x13, 6, 3);
    assert_eq!(c.read_rom(0x4000), 1);
    c.write_rom(0x2000, 0);
    assert_eq!(c.read_rom(0x4000), 1);
    c.write_rom(0x2000, 0x7F);
    assert_eq!(c.read_rom(0x4000), 0x7F);
    c.write_rom(0x2000, 0x85);
    assert_eq!(c.read_rom(0x4000), 5);
    c.write_rom(0x0000, 0x0A);
    for bank in 0..4u8 {
        c.write_rom(0x4000, bank);
        c.write_ram(0xA010, 0x20 + bank);
    }
    for bank in 0..4u8 {
        c.write_rom(0x4000, bank);
        assert_eq!(c.read_ram(0xA010), 0x20 + bank);
    }
    assert!(c.take_ram_dirty());
}

#[test]
fn rtc_counts_and_rolls_over() {
    let mut c = cart(4, 0x10, 1, 2);
    c.write_rom(0x0000, 0x0A);
    tick(&mut c, u64::from(TICKS_PER_SECOND) - 1);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0), 0);
    tick(&mut c, 1);
    assert_eq!(read_reg(&mut c, 0), 0, "latched value frozen");
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0), 1);
    // 59 s, 59 min, 23 h -> next second rolls everything over.
    write_reg(&mut c, 0, 59);
    write_reg(&mut c, 1, 59);
    write_reg(&mut c, 2, 23);
    tick(&mut c, u64::from(TICKS_PER_SECOND));
    latch(&mut c);
    assert_eq!(
        [
            read_reg(&mut c, 0),
            read_reg(&mut c, 1),
            read_reg(&mut c, 2)
        ],
        [0, 0, 0]
    );
    assert_eq!(read_reg(&mut c, 3), 1);
    assert!(!c.take_ram_dirty() || c.battery_ram().is_some());
}

#[test]
fn rtc_latch_requires_zero_then_one() {
    let mut c = cart(4, 0x0F, 1, 0);
    c.write_rom(0x0000, 0x0A);
    tick(&mut c, u64::from(TICKS_PER_SECOND));
    c.write_rom(0x6000, 1);
    c.write_rom(0x6000, 1);
    assert_eq!(read_reg(&mut c, 0), 0);
    c.write_rom(0x6000, 0);
    c.write_rom(0x6000, 1);
    assert_eq!(read_reg(&mut c, 0), 1);
    // Writing seconds clears the sub-second counter.
    tick(&mut c, u64::from(TICKS_PER_SECOND) / 2);
    write_reg(&mut c, 0, 10);
    tick(&mut c, u64::from(TICKS_PER_SECOND) - 1);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0), 10);
    assert!(!c.take_ram_dirty(), "RTC writes do not dirty the RAM");
}

#[test]
fn rtc_halt_and_day_carry() {
    let mut c = cart(4, 0x10, 1, 2);
    c.write_rom(0x0000, 0x0A);
    write_reg(&mut c, 4, 0x40);
    tick(&mut c, u64::from(TICKS_PER_SECOND) * 2);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0), 0);
    assert_eq!(read_reg(&mut c, 4), 0x40);
    // Day 511 23:59:59 -> wraps to day 0 with carry set.
    write_reg(&mut c, 3, 0xFF);
    write_reg(&mut c, 4, 0x01);
    write_reg(&mut c, 2, 23);
    write_reg(&mut c, 1, 59);
    write_reg(&mut c, 0, 59);
    tick(&mut c, u64::from(TICKS_PER_SECOND));
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 3), 0);
    assert_eq!(read_reg(&mut c, 4), 0x80, "carry set, day high bit cleared");
    write_reg(&mut c, 2, 23);
    write_reg(&mut c, 1, 59);
    write_reg(&mut c, 0, 59);
    tick(&mut c, u64::from(TICKS_PER_SECOND));
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 3), 1);
    assert_eq!(read_reg(&mut c, 4), 0x80, "carry is sticky");
    write_reg(&mut c, 4, 0x00);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 4), 0x00);
}

#[test]
fn rtc_state_round_trip_and_disabled() {
    let mut c = cart(4, 0x10, 1, 2);
    c.write_rom(0x0000, 0x0A);
    write_reg(&mut c, 1, 7);
    tick(&mut c, u64::from(TICKS_PER_SECOND) + 5);
    latch(&mut c);
    tick(&mut c, 123);
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut d = cart(4, 0x10, 1, 2);
    d.load_state(&mut StateReader::new(&bytes)).unwrap();
    // 1 s + 5 ticks elapsed before the latch, so the latched seconds are 1.
    assert_eq!(read_reg(&mut d, 0), 1);
    assert_eq!(read_reg(&mut d, 1), 7);
    tick(&mut c, u64::from(TICKS_PER_SECOND));
    tick(&mut d, u64::from(TICKS_PER_SECOND));
    latch(&mut c);
    latch(&mut d);
    assert_eq!(read_reg(&mut c, 0), read_reg(&mut d, 0));
    assert_eq!(read_reg(&mut d, 0), 2);
    // Access disabled: RTC registers are not visible.
    d.write_rom(0x0000, 0x00);
    assert_eq!(d.read_ram(0xA000), 0xFF);
}

#[test]
fn mbc3_without_rtc_ignores_clock() {
    let mut c = cart(4, 0x13, 1, 2);
    c.write_rom(0x0000, 0x0A);
    c.write_rom(0x4000, 0x08);
    tick(&mut c, 10);
    c.write_ram(0xA000, 5);
    assert_eq!(c.read_ram(0xA000), 0xFF);
    assert!(!c.take_ram_dirty());
}
