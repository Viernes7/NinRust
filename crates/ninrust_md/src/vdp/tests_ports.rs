//! Tests for the control and data ports.

use super::Vdp;
use ninrust_core::state_format::{StateReader, StateWriter};

fn set_reg(v: &mut Vdp, reg: u16, val: u16) {
    v.write_control(0x8000 | (reg << 8) | val);
}

/// Sets the access code and address with a two-word command.
fn command(v: &mut Vdp, code: u16, addr: u16) {
    v.write_control(((code & 3) << 14) | (addr & 0x3FFF));
    v.write_control(((code >> 2) << 4) | (addr >> 14));
}

#[test]
fn register_write_through_control_port() {
    let mut v = Vdp::new(false);
    set_reg(&mut v, 1, 0x64);
    set_reg(&mut v, 15, 2);
    assert_eq!(v.regs().0[1], 0x64);
    assert!(v.regs().display_enabled());
    assert_eq!(v.regs().auto_increment(), 2);
}

#[test]
fn two_word_command_and_vram_autoincrement() {
    let mut v = Vdp::new(false);
    set_reg(&mut v, 15, 2);
    command(&mut v, 1, 0x1234);
    v.write_data(0xAABB);
    v.write_data(0xCCDD);
    assert_eq!(v.memory().vram[0x1234], 0xAA);
    assert_eq!(v.memory().vram[0x1237], 0xDD);
    command(&mut v, 0, 0x1234);
    assert_eq!(v.read_data(), 0xAABB);
    assert_eq!(v.read_data(), 0xCCDD);
}

#[test]
fn odd_vram_write_swaps_bytes() {
    let mut v = Vdp::new(false);
    set_reg(&mut v, 15, 2);
    command(&mut v, 1, 0x0101);
    v.write_data(0x1122);
    assert_eq!(v.memory().vram[0x100], 0x22);
    assert_eq!(v.memory().vram[0x101], 0x11);
}

#[test]
fn cram_and_vsram_access() {
    let mut v = Vdp::new(false);
    set_reg(&mut v, 15, 2);
    command(&mut v, 3, 0x0004);
    v.write_data(0x0EEE);
    assert_eq!(v.memory().cram[2], 0x0EEE);
    command(&mut v, 8, 0x0004);
    assert_eq!(v.read_data(), 0x0EEE);
    command(&mut v, 5, 0x0002);
    v.write_data(0x0123);
    assert_eq!(v.memory().vsram[1], 0x0123);
    command(&mut v, 4, 0x0002);
    assert_eq!(v.read_data(), 0x0123);
}

#[test]
fn state_round_trip() {
    let mut v = Vdp::new(false);
    set_reg(&mut v, 15, 2);
    command(&mut v, 1, 0x0040);
    v.write_data(0x5566);
    v.start_line();
    let mut w = StateWriter::new();
    v.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut v2 = Vdp::new(false);
    let mut r = StateReader::new(&bytes);
    assert!(v2.load_state(&mut r).is_ok());
    assert_eq!(v2.memory(), v.memory());
    assert_eq!(v2.regs(), v.regs());
    assert_eq!(v2.current_line(), v.current_line());
    let mut w2 = StateWriter::new();
    v2.save_state(&mut w2);
    assert_eq!(w2.into_bytes(), bytes);
    let mut pal = Vdp::new(true);
    assert!(pal.load_state(&mut StateReader::new(&bytes)).is_err());
}
