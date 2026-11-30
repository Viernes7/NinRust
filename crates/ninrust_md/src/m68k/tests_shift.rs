//! Tests for shifts and rotates.

use super::test_bus::setup;

const C: u16 = 1;
const X: u16 = 16;

#[test]
fn lsl_lsr_counts() {
    let (mut cpu, mut bus) = setup(&[0xE3A8, 0xE2A8, 0xE3A8]);
    cpu.set_d(0, 0x8000_0001);
    cpu.set_d(1, 1);
    assert_eq!(cpu.step(&mut bus), 8 + 2);
    assert_eq!(cpu.d(0), 2);
    assert!(cpu.sr() & (C | X) == C | X);
    cpu.set_d(1, 0);
    cpu.set_sr(0x2000 | X);
    assert_eq!(cpu.step(&mut bus), 8);
    assert_eq!(cpu.d(0), 2);
    assert_eq!(cpu.sr() & 0x1F, X);
    cpu.set_d(1, 40);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0), 0);
    assert!(cpu.sr() & C == 0);
}

#[test]
fn asr_keeps_sign_and_asl_overflows() {
    let (mut cpu, mut bus) = setup(&[0xE220, 0xE320]);
    cpu.set_d(0, 0x80);
    cpu.set_d(1, 3);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0) & 0xFF, 0xF0);
    cpu.set_d(0, 0x40);
    cpu.set_d(1, 1);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0) & 0xFF, 0x80);
    assert!(cpu.sr() & 2 != 0);
}

#[test]
fn rotates_and_rotates_through_extend() {
    let (mut cpu, mut bus) = setup(&[0xE3B8, 0xE2B8, 0xE3B0, 0xE2B0]);
    cpu.set_d(0, 0x8000_0001);
    cpu.set_d(1, 1);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0), 0x0000_0003);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0), 0x8000_0001);
    cpu.set_sr(0x2000 | X);
    cpu.set_d(0, 0);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0), 1);
    assert!(cpu.sr() & X == 0);
    cpu.set_d(0, 1);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0), 0);
    assert!(cpu.sr() & X != 0);
}

#[test]
fn rotate_count_above_32() {
    let (mut cpu, mut bus) = setup(&[0xE3B8]);
    cpu.set_d(0, 0x1234_5678);
    cpu.set_d(1, 36);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0), 0x1234_5678u32.rotate_left(4));
}
