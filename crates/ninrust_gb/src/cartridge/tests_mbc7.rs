use super::header::test_support::make_rom;
use super::*;
use ninrust_core::{Button, InputState};

fn cart() -> Cartridge {
    let mut c = Cartridge::new(&make_rom(64, 0x22, 5, 0)).unwrap();
    c.write_rom(0x0000, 0x0A);
    c.write_rom(0x4000, 0x40);
    c
}

fn port(c: &mut Cartridge, v: u8) {
    c.write_ram(0xA080, v);
}

/// Clocks one bit into the EEPROM (CS high).
fn bit(c: &mut Cartridge, b: u8) {
    port(c, 0x80 | (b << 1));
    port(c, 0xC0 | (b << 1));
    port(c, 0x80 | (b << 1));
}

fn send(c: &mut Cartridge, value: u32, bits: u32) {
    for i in (0..bits).rev() {
        bit(c, ((value >> i) & 1) as u8);
    }
}

fn command(c: &mut Cartridge, op: u32, addr: u32) {
    port(c, 0x00);
    port(c, 0x80);
    send(c, 1, 1);
    send(c, (op << 7) | addr, 9);
}

fn finish(c: &mut Cartridge) {
    port(c, 0x00);
}

fn read_word(c: &mut Cartridge, addr: u32) -> u16 {
    command(c, 0b10, addr);
    let mut w = 0u16;
    for _ in 0..16 {
        port(c, 0xC0);
        w = (w << 1) | u16::from(c.read_ram(0xA080) & 1);
        port(c, 0x80);
    }
    finish(c);
    w
}

fn write_word(c: &mut Cartridge, addr: u32, v: u16) {
    command(c, 0b01, addr);
    send(c, u32::from(v), 16);
    finish(c);
}

fn accel(c: &mut Cartridge) -> (u16, u16) {
    c.write_ram(0xA000, 0x55);
    c.write_ram(0xA010, 0xAA);
    let x = u16::from(c.read_ram(0xA020)) | u16::from(c.read_ram(0xA030)) << 8;
    let y = u16::from(c.read_ram(0xA040)) | u16::from(c.read_ram(0xA050)) << 8;
    (x, y)
}

#[test]
fn header_maps_to_mbc7_with_blank_eeprom() {
    let c = cart();
    assert_eq!(c.header().mbc_kind().unwrap(), MbcKind::Mbc7);
    assert!(c.has_battery());
    assert_eq!(c.battery_ram(), Some(&[0xFFu8; 256][..]));
}

#[test]
fn rom_bank_masks_to_seven_bits() {
    let mut c = cart();
    c.write_rom(0x2000, 0x05);
    assert_eq!(c.read_rom(0x4000), 5);
    c.write_rom(0x2000, 0x85);
    assert_eq!(c.read_rom(0x4000), 5);
    c.write_rom(0x2000, 0);
    assert_eq!(c.read_rom(0x4000), 0);
}

#[test]
fn io_needs_both_keys() {
    let mut c = Cartridge::new(&make_rom(64, 0x22, 5, 0)).unwrap();
    assert_eq!(c.read_ram(0xA020), 0xFF);
    c.write_rom(0x0000, 0x0A);
    assert_eq!(c.read_ram(0xA020), 0xFF);
    c.write_rom(0x4000, 0x40);
    assert_eq!(accel(&mut c), (0x81D0, 0x81D0));
    assert_eq!(c.read_ram(0xB000), 0xFF);
    c.write_rom(0x0000, 0x00);
    assert_eq!(c.read_ram(0xA020), 0xFF);
}

/// Tilting right (`R`) lowers the X value below the centre, tilting left
/// (`L`) raises it above the centre; `Y` (back) lowers the Y value.
#[test]
fn tilt_ramps_clamps_and_returns() {
    let mut c = cart();
    let mut held = InputState::new();
    held.press(0, Button::R);
    for _ in 0..30 {
        c.set_tilt(&held);
    }
    assert_eq!(accel(&mut c).0, 0x81D0 - 0xC0);
    for _ in 0..30 {
        c.set_tilt(&InputState::new());
    }
    assert_eq!(accel(&mut c), (0x81D0, 0x81D0));
    let mut left = InputState::new();
    left.press(0, Button::L);
    for _ in 0..30 {
        c.set_tilt(&left);
    }
    assert_eq!(accel(&mut c).0, 0x81D0 + 0xC0);
    for _ in 0..30 {
        c.set_tilt(&InputState::new());
    }
    let mut left_back = InputState::new();
    left_back.press(0, Button::L);
    left_back.press(0, Button::Y);
    for _ in 0..3 {
        c.set_tilt(&left_back);
    }
    assert_eq!(accel(&mut c), (0x81D0 + 0x18, 0x81D0 - 0x18));
}

#[test]
fn eeprom_write_read_and_protection() {
    let mut c = cart();
    write_word(&mut c, 5, 0x1234);
    assert_eq!(read_word(&mut c, 5), 0xFFFF);
    assert!(!c.take_ram_dirty());
    command(&mut c, 0b00, 0b1100000);
    finish(&mut c);
    write_word(&mut c, 5, 0x1234);
    assert_eq!(read_word(&mut c, 5), 0x1234);
    assert!(c.take_ram_dirty());
    assert_eq!(&c.battery_ram().unwrap()[10..12], &[0x12, 0x34]);
    command(&mut c, 0b00, 0b0000000);
    finish(&mut c);
    write_word(&mut c, 5, 0x0001);
    assert_eq!(read_word(&mut c, 5), 0x1234);
}

#[test]
fn eeprom_erase_eral_wral_and_ready() {
    let mut c = cart();
    command(&mut c, 0b00, 0b1100000);
    finish(&mut c);
    command(&mut c, 0b00, 0b0100000);
    send(&mut c, 0xABCD, 16);
    assert_eq!(c.read_ram(0xA080) & 1, 1);
    finish(&mut c);
    assert_eq!(read_word(&mut c, 127), 0xABCD);
    command(&mut c, 0b11, 3);
    finish(&mut c);
    assert_eq!(read_word(&mut c, 3), 0xFFFF);
    assert_eq!(read_word(&mut c, 4), 0xABCD);
    command(&mut c, 0b00, 0b1000000);
    finish(&mut c);
    assert!(c.battery_ram().unwrap().iter().all(|&b| b == 0xFF));
}

#[test]
fn load_battery_ram_checks_length() {
    let mut c = cart();
    assert!(c.load_battery_ram(&[0; 10]).is_err());
    c.load_battery_ram(&[0x11; 256]).unwrap();
    assert_eq!(c.battery_ram().unwrap()[255], 0x11);
}

#[test]
fn save_state_round_trip() {
    let mut c = cart();
    command(&mut c, 0b00, 0b1100000);
    finish(&mut c);
    write_word(&mut c, 9, 0xBEEF);
    let mut held = InputState::new();
    held.press(0, Button::X);
    for _ in 0..4 {
        c.set_tilt(&held);
    }
    c.write_ram(0xA000, 0x55);
    c.write_ram(0xA010, 0xAA);
    c.write_rom(0x2000, 7);
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut d = Cartridge::new(&make_rom(64, 0x22, 5, 0)).unwrap();
    d.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(d.read_rom(0x4000), 7);
    assert_eq!(d.battery_ram(), c.battery_ram());
    assert_eq!(d.read_ram(0xA040), c.read_ram(0xA040));
    assert_eq!(d.read_ram(0xA040), 0xF0);
    assert_eq!(d.read_ram(0xA050), 0x81);
    assert_eq!(read_word(&mut d, 9), 0xBEEF);
}

fn frame(c: &mut Cartridge, buttons: &[Button]) -> (u16, u16) {
    let mut input = InputState::new();
    for b in buttons {
        input.press(0, *b);
    }
    c.set_tilt(&input);
    accel(c)
}

const JUMP: u16 = 0x81D0 + crate::mbc::mbc7::PULSE_VALUE as u16;

#[test]
fn jump_pulse_lasts_exact_frames_then_returns() {
    let mut c = cart();
    for i in 0..crate::mbc::mbc7::PULSE_FRAMES {
        assert_eq!(frame(&mut c, &[Button::Z]), (0x81D0, JUMP), "frame {i}");
    }
    assert_eq!(frame(&mut c, &[Button::Z]), (0x81D0, 0x81D0));
    assert_eq!(frame(&mut c, &[]), (0x81D0, 0x81D0));
}

#[test]
fn jump_pulse_returns_to_held_tilt_and_holding_does_not_repeat() {
    let mut c = cart();
    let held = [Button::Z, Button::R];
    let mut ys = Vec::new();
    for _ in 0..8 {
        ys.push(frame(&mut c, &held));
    }
    let n = usize::from(crate::mbc::mbc7::PULSE_FRAMES);
    assert!(ys[..n].iter().all(|&(_, y)| y == JUMP));
    assert!(ys[n..].iter().all(|&(_, y)| y == 0x81D0));
    assert_eq!(ys[7].0, 0x81D0 - 0x40);
    // Releasing and pressing again pulses once more.
    frame(&mut c, &[]);
    assert_eq!(frame(&mut c, &[Button::Z]).1, JUMP);
}

#[test]
fn jump_pulse_replaces_held_y_tilt_then_resumes_it() {
    let mut c = cart();
    for _ in 0..30 {
        frame(&mut c, &[Button::Y]);
    }
    assert_eq!(frame(&mut c, &[Button::Y, Button::Z]).1, JUMP);
    for _ in 1..crate::mbc::mbc7::PULSE_FRAMES {
        frame(&mut c, &[Button::Y, Button::Z]);
    }
    assert_eq!(frame(&mut c, &[Button::Y, Button::Z]).1, 0x81D0 - 0xC0);
}

#[test]
fn save_state_keeps_pulse_mid_flight() {
    let mut c = cart();
    frame(&mut c, &[Button::Z]);
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut d = cart();
    d.load_state(&mut StateReader::new(&bytes)).unwrap();
    // The pulse continues and Z being held does not restart it.
    assert_eq!(frame(&mut d, &[Button::Z]).1, JUMP);
    assert_eq!(frame(&mut d, &[Button::Z]).1, 0x81D0);
    assert_eq!(frame(&mut d, &[Button::Z]).1, 0x81D0);
}

#[test]
fn state_written_before_the_pulse_still_loads() {
    let c = cart();
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    let mut bytes = w.into_bytes();
    // Old layout: the latch flag was a plain 0/1 byte (offset 4 after bank, keys).
    assert_eq!(bytes[3], 0);
    bytes[3] = 1;
    let mut d = cart();
    d.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(frame(&mut d, &[]), (0x81D0, 0x81D0));
    assert_eq!(frame(&mut d, &[Button::Z]).1, JUMP);
}
