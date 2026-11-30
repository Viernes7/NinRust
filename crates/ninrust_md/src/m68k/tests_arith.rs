//! Tests for arithmetic, BCD, multiply and divide.

use super::test_bus::setup;

const C: u16 = 1;
const V: u16 = 2;
const Z: u16 = 4;
const N: u16 = 8;
const X: u16 = 16;

fn ccr(cpu: &super::M68k) -> u16 {
    cpu.sr() & 0x1F
}

#[test]
fn add_byte_carry_and_overflow() {
    let (mut cpu, mut bus) = setup(&[0xD200]);
    cpu.set_d(0, 0x80);
    cpu.set_d(1, 0x80);
    assert_eq!(cpu.step(&mut bus), 4);
    assert_eq!(cpu.d(1), 0);
    assert_eq!(ccr(&cpu), C | X | V | Z);
}

#[test]
fn add_word_and_long_flags() {
    let (mut cpu, mut bus) = setup(&[0xD240, 0xD280]);
    cpu.set_d(0, 0x7FFF);
    cpu.set_d(1, 1);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(1), 0x8000);
    assert_eq!(ccr(&cpu), N | V);
    cpu.set_d(0, 0xFFFF_FFFF);
    cpu.set_d(1, 1);
    assert_eq!(cpu.step(&mut bus), 8);
    assert_eq!(cpu.d(1), 0);
    assert_eq!(ccr(&cpu), C | X | Z);
}

#[test]
fn sub_cmp_neg_flags() {
    let (mut cpu, mut bus) = setup(&[0x9200, 0xB240, 0x4480]);
    cpu.set_d(0, 1);
    cpu.set_d(1, 0x80);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(1) & 0xFF, 0x7F);
    assert_eq!(ccr(&cpu), V);
    cpu.set_d(0, 0x10);
    cpu.set_d(1, 0x10);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(1), 0x10);
    assert!(cpu.sr() & Z != 0);
    cpu.set_d(0, 0x8000_0000);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0), 0x8000_0000);
    assert_eq!(ccr(&cpu) & (N | V | C | X), N | V | C | X);
}

#[test]
fn addx_keeps_zero_sticky() {
    let (mut cpu, mut bus) = setup(&[0xD340, 0xD340]);
    cpu.set_sr(0x2000 | Z | X);
    cpu.set_d(0, 0xFFFF);
    cpu.set_d(1, 0);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(1) & 0xFFFF, 0);
    assert!(cpu.sr() & Z != 0 && cpu.sr() & C != 0);
    cpu.set_sr(0x2000 | Z);
    cpu.set_d(0, 1);
    cpu.set_d(1, 1);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(1) & 0xFFFF, 2);
    assert!(cpu.sr() & Z == 0);
}

#[test]
fn bcd_instructions() {
    let (mut cpu, mut bus) = setup(&[0xC300, 0x8300, 0x4800]);
    cpu.set_d(0, 0x19);
    cpu.set_d(1, 0x28);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(1) & 0xFF, 0x47);
    cpu.set_d(0, 0x19);
    cpu.set_d(1, 0x47);
    cpu.set_sr(0x2000 | Z);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(1) & 0xFF, 0x28);
    cpu.set_d(0, 0x01);
    cpu.set_sr(0x2000);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(0) & 0xFF, 0x99);
    assert!(cpu.sr() & C != 0);
}

#[test]
fn divu_normal_overflow_and_zero() {
    let (mut cpu, mut bus) = setup(&[0x82C0, 0x82C0, 0x82C0]);
    cpu.set_d(0, 7);
    cpu.set_d(1, 100);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(1), (2 << 16) | 14);
    cpu.set_d(0, 1);
    cpu.set_d(1, 0x0002_0000);
    assert_eq!(cpu.step(&mut bus), 10);
    assert_eq!(cpu.d(1), 0x0002_0000);
    assert!(cpu.sr() & V != 0);
    cpu.set_d(0, 0);
    cpu.step(&mut bus);
    assert_eq!(cpu.pc(), 0x4000);
    assert_eq!(bus.get32(0x7FFC), 0x1006);
}

#[test]
fn divs_signs() {
    let (mut cpu, mut bus) = setup(&[0x83C0]);
    cpu.set_d(0, 7);
    cpu.set_d(1, (-100i32) as u32);
    cpu.step(&mut bus);
    assert_eq!(cpu.d(1), ((-2i32 as u32) << 16) | 0xFFF2);
    assert!(cpu.sr() & N != 0);
}

#[test]
fn mul_cycles_and_values() {
    let (mut cpu, mut bus) = setup(&[0xC2C0, 0xC3C0]);
    cpu.set_d(0, 0x0003);
    cpu.set_d(1, 5);
    assert_eq!(cpu.step(&mut bus), 38 + 4);
    assert_eq!(cpu.d(1), 15);
    cpu.set_d(0, 0xFFFF);
    cpu.set_d(1, 2);
    assert_eq!(cpu.step(&mut bus), 38 + 2);
    assert_eq!(cpu.d(1) as i32, -2);
}
