//! Arithmetic, NMI, auto-read and serial joypad tests.

use super::CpuIo;
use ninrust_core::state_format::{StateReader, StateWriter};

#[test]
fn multiplication() {
    let mut io = CpuIo::new();
    io.write(0x4202, 200);
    io.write(0x4203, 100);
    assert_eq!(io.read(0x4216, 0), (20000u16 & 0xFF) as u8);
    assert_eq!(io.read(0x4217, 0), (20000u16 >> 8) as u8);
}

#[test]
fn division_and_by_zero() {
    let mut io = CpuIo::new();
    io.write(0x4204, 0x39);
    io.write(0x4205, 0x30); // 12345
    io.write(0x4206, 10);
    assert_eq!(io.read(0x4214, 0), (1234u16 & 0xFF) as u8);
    assert_eq!(io.read(0x4215, 0), (1234u16 >> 8) as u8);
    assert_eq!(io.read(0x4216, 0), 5);
    io.write(0x4206, 0);
    assert_eq!(io.read(0x4214, 0), 0xFF);
    assert_eq!(io.read(0x4215, 0), 0xFF);
    assert_eq!(io.read(0x4216, 0), 0x39);
    assert_eq!(io.read(0x4217, 0), 0x30);
}

#[test]
fn rdnmi_clears_on_read_and_nmi_needs_enable() {
    let mut io = CpuIo::new();
    io.on_line(225, 225);
    assert!(!io.nmi_edge());
    assert_eq!(io.read(0x4210, 0x70), 0x80 | 0x70 | 2);
    assert_eq!(io.read(0x4210, 0) & 0x80, 0);
    io.write(0x4200, 0x80);
    io.on_line(0, 225);
    io.on_line(225, 225);
    assert!(io.nmi_edge());
    assert!(!io.nmi_edge());
    assert_eq!(io.read(0x4212, 0) & 0x80, 0x80);
}

#[test]
fn enabling_nmi_during_vblank_with_flag_raises_edge() {
    let mut io = CpuIo::new();
    io.on_line(225, 225);
    io.write(0x4200, 0x80);
    assert!(io.nmi_edge());
}

#[test]
fn auto_read_places_buttons() {
    let mut io = CpuIo::new();
    // B, Start, Right and A pressed.
    io.set_joypads([0x8000 | 0x1000 | 0x0100 | 0x0080, 0x4000]);
    io.write(0x4200, 1);
    io.on_line(225, 225);
    assert_eq!(io.read(0x4219, 0), 0x91);
    assert_eq!(io.read(0x4218, 0), 0x80);
    assert_eq!(io.read(0x421B, 0), 0x40);
    assert_eq!(io.read(0x4212, 0) & 1, 1);
    io.advance_auto_read(4000);
    assert_eq!(io.read(0x4212, 0) & 1, 1);
    io.advance_auto_read(224);
    assert_eq!(io.read(0x4212, 0) & 1, 0);
}

#[test]
fn serial_read_16_bits_then_ones() {
    let mut io = CpuIo::new();
    io.set_joypads([0b1010_0000_0000_0000, 0]);
    io.write(0x4016, 1);
    io.write(0x4016, 0);
    let bits: Vec<u8> = (0..18).map(|_| io.read(0x4016, 0xFC) & 1).collect();
    let mut expect = vec![1, 0, 1];
    expect.extend([0; 13]);
    expect.extend([1, 1]);
    assert_eq!(bits, expect);
    assert_eq!(io.read(0x4016, 0xFC) & 0xFC, 0xFC);
    assert_eq!(io.read(0x4017, 0) & 1, 0);
}

#[test]
fn hv_latch_request_and_misc_registers() {
    let mut io = CpuIo::new();
    assert!(!io.take_hv_latch_request());
    io.write(0x4201, 0x7F);
    assert!(io.take_hv_latch_request());
    assert_eq!(io.read(0x4213, 0), 0x7F);
    io.write(0x420B, 5);
    io.write(0x420C, 6);
    io.write(0x420D, 1);
    assert_eq!(io.take_mdmaen(), 5);
    assert_eq!(io.take_mdmaen(), 0);
    assert_eq!(io.hdmaen(), 6);
    assert!(io.fast_rom());
}

#[test]
fn state_round_trip() {
    let mut io = CpuIo::new();
    io.set_joypads([0x1234, 0x5678]);
    io.write(0x4200, 0xB1);
    io.write(0x4207, 0x22);
    io.write(0x4208, 1);
    io.write(0x4016, 1);
    io.on_line(225, 225);
    let mut w = StateWriter::new();
    io.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = CpuIo::new();
    b.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(io, b);
}
