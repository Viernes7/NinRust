//! Tests for moves, TAS, CHK, LINK and state saving.

use super::M68k;
use super::test_bus::setup;
use ninrust_core::state_format::{StateReader, StateWriter};

#[test]
fn move_sets_flags_and_sizes() {
    let (mut cpu, mut bus) = setup(&[0x2200, 0x3200, 0x7EFF]);
    cpu.set_d(0, 0x8000_0000);
    cpu.set_d(1, 0x1111_1111);
    assert_eq!(cpu.step(&mut bus), 4);
    assert_eq!(cpu.d(1), 0x8000_0000);
    assert_eq!(cpu.sr() & 0xF, 8);
    cpu.set_d(0, 0x0000_0000);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(1), 0x8000_0000);
    assert_eq!(cpu.sr() & 0xF, 4);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(7), 0xFFFF_FFFF);
}

#[test]
fn tas_does_not_write_memory() {
    let (mut cpu, mut bus) = setup(&[0x4AD0]);
    cpu.set_a(0, 0x2000);
    bus.mem[0x2000] = 0x00;
    assert_eq!(cpu.step(&mut bus), 14);
    assert_eq!(bus.mem[0x2000], 0);
    assert!(cpu.sr() & 4 != 0);
}

#[test]
fn chk_traps_when_out_of_bounds() {
    let (mut cpu, mut bus) = setup(&[0x4380, 0x4380]);
    cpu.set_d(0, 10);
    cpu.set_d(1, 5);
    assert_eq!(cpu.step(&mut bus), 10);
    cpu.set_d(1, 11);
    bus.put32(6 * 4, 0x5000);
    assert_eq!(cpu.step(&mut bus), 40);
    assert_eq!(cpu.pc(), 0x5000);
}

#[test]
fn link_and_unlk() {
    let (mut cpu, mut bus) = setup(&[0x4E56, 0xFFF8, 0x4E5E]);
    cpu.set_a(6, 0x1234);
    let sp = cpu.a(7);
    assert_eq!(cpu.step(&mut bus), 16);
    assert_eq!(cpu.a(6), sp - 4);
    assert_eq!(cpu.a(7), sp - 12);
    assert_eq!(cpu.step(&mut bus), 12);
    assert_eq!((cpu.a(6), cpu.a(7)), (0x1234, sp));
}

#[test]
fn movep_word_round_trip() {
    let (mut cpu, mut bus) = setup(&[0x0188, 0x0004, 0x0108, 0x0004]);
    cpu.set_d(0, 0xAABB);
    cpu.set_a(0, 0x2000);
    assert_eq!(cpu.step(&mut bus), 16);
    assert_eq!((bus.mem[0x2004], bus.mem[0x2006]), (0xAA, 0xBB));
    cpu.set_d(0, 0);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0), 0xAABB);
}

#[test]
fn illegal_and_line_a_exceptions() {
    let (mut cpu, mut bus) = setup(&[0x4AFC, 0xA000]);
    cpu.step(&mut bus);
    assert_eq!(cpu.pc(), 0x4000);
    assert_eq!(bus.get32(cpu.ssp() + 2), 0x1000);
    cpu.set_pc(0x1002);
    bus.put32(10 * 4, 0x5000);
    cpu.step(&mut bus);
    assert_eq!(cpu.pc(), 0x5000);
}

#[test]
fn state_round_trip() {
    let (mut cpu, mut bus) = setup(&[0x4E71]);
    cpu.set_d(3, 0xDEAD_BEEF);
    cpu.set_a(2, 0x1234_5678);
    cpu.step(&mut bus);
    let mut w = StateWriter::new();
    cpu.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut other = M68k::new();
    let mut r = StateReader::new(&bytes);
    assert!(other.load_state(&mut r).is_ok());
    assert_eq!(
        (other.d(3), other.a(2), other.pc(), other.sr()),
        (0xDEAD_BEEF, 0x1234_5678, cpu.pc(), cpu.sr())
    );
}
