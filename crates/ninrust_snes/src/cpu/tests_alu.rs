//! Arithmetic, flags and mode-switch tests.

use super::tests_support::setup;
use super::{FLAG_C, FLAG_N, FLAG_V, FLAG_Z};

#[test]
fn adc_binary_8bit_sets_overflow() {
    let (mut cpu, mut bus) = setup(&[0x69, 0x50], false);
    let mut r = *cpu.regs();
    r.a = 0x50;
    cpu.set_regs(r);
    cpu.step(&mut bus);
    let r = cpu.regs();
    assert_eq!(r.a & 0xFF, 0xA0);
    assert_eq!(r.p & (FLAG_V | FLAG_N | FLAG_C | FLAG_Z), FLAG_V | FLAG_N);
}

#[test]
fn adc_decimal_8bit() {
    let (mut cpu, mut bus) = setup(&[0xF8, 0x69, 0x27, 0x69, 0x99], false);
    let mut r = *cpu.regs();
    r.a = 0x15;
    cpu.set_regs(r);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().a & 0xFF, 0x42);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().a & 0xFF, 0x41);
    assert!(cpu.regs().p & FLAG_C != 0);
}

#[test]
fn adc_decimal_16bit() {
    let (mut cpu, mut bus) = setup(&[0x69, 0x67, 0x45], true);
    let mut r = *cpu.regs();
    r.a = 0x1234;
    r.p = 0x08;
    cpu.set_regs(r);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().a, 0x5801);
    assert_eq!(bus.log.len(), 3);
}

#[test]
fn sbc_decimal_8bit_and_binary_16bit() {
    let (mut cpu, mut bus) = setup(&[0xE9, 0x15], false);
    let mut r = *cpu.regs();
    r.a = 0x42;
    r.p |= FLAG_C | 0x08;
    cpu.set_regs(r);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().a & 0xFF, 0x27);
    assert!(cpu.regs().p & FLAG_C != 0);

    let (mut cpu, mut bus) = setup(&[0xE9, 0x01, 0x00], true);
    let mut r = *cpu.regs();
    r.p |= FLAG_C;
    cpu.set_regs(r);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().a, 0xFFFF);
    assert!(cpu.regs().p & FLAG_C == 0);
    assert!(cpu.regs().p & FLAG_N != 0);
}

#[test]
fn xce_switches_modes_and_clears_index_high_bytes() {
    // CLC; XCE (to native); REP #$30; LDX #$1234; SEC; XCE (to emulation)
    let prog = [0x18, 0xFB, 0xC2, 0x30, 0xA2, 0x34, 0x12, 0x38, 0xFB];
    let (mut cpu, mut bus) = setup(&prog, false);
    for _ in 0..2 {
        cpu.step(&mut bus);
    }
    assert!(!cpu.regs().e);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().x, 0x1234);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    let r = cpu.regs();
    assert!(r.e);
    assert_eq!(r.x, 0x34);
    assert_eq!(r.s >> 8, 1);
    assert_eq!(r.p & 0x30, 0x30);
}

#[test]
fn direct_page_wraps_in_emulation_with_dl_zero() {
    let (mut cpu, mut bus) = setup(&[0xB5, 0xF0], false);
    let mut r = *cpu.regs();
    r.x = 0x20;
    r.d = 0x1200;
    cpu.set_regs(r);
    bus.mem[0x1210] = 0x77;
    bus.mem[0x1310] = 0x11;
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().a & 0xFF, 0x77);
    assert_eq!(bus.log.len(), 4);
}

#[test]
fn indexed_page_cross_costs_one_cycle() {
    let (mut cpu, mut bus) = setup(&[0xBD, 0xF0, 0x20, 0xBD, 0x10, 0x20], false);
    let mut r = *cpu.regs();
    r.x = 0x20;
    cpu.set_regs(r);
    cpu.step(&mut bus);
    assert_eq!(bus.log.len(), 5);
    bus.log.clear();
    cpu.step(&mut bus);
    assert_eq!(bus.log.len(), 4);
}
