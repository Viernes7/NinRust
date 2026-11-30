//! Interrupt, HALT and state tests.

use super::Z80;
use super::test_bus::TestBus;
use ninrust_core::state_format::{StateReader, StateWriter};

fn setup(code: &[u8]) -> (Z80, TestBus) {
    let mut bus = TestBus::new();
    bus.load(0, code);
    let mut cpu = Z80::new();
    cpu.reset();
    cpu.regs_mut().sp = 0x8000;
    (cpu, bus)
}

#[test]
fn im1_takes_13_cycles_and_jumps_to_38() {
    let (mut cpu, mut bus) = setup(&[0xED, 0x56, 0xFB, 0x00, 0x00]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    bus.int = true;
    let t = cpu.step(&mut bus);
    assert_eq!(t, 13);
    assert_eq!(cpu.pc(), 0x38);
    assert!(!cpu.regs().iff1);
    assert_eq!(cpu.regs().sp, 0x7FFE);
    assert_eq!(bus.mem[0x7FFE], 0x04);
}

#[test]
fn im2_reads_vector_table() {
    let (mut cpu, mut bus) = setup(&[0xED, 0x5E, 0xFB, 0x00, 0x00]);
    bus.load(0x20FF, &[0x34, 0x12]);
    cpu.regs_mut().i = 0x20;
    for _ in 0..4 {
        cpu.step(&mut bus);
    }
    bus.int = true;
    let t = cpu.step(&mut bus);
    assert_eq!(t, 19);
    assert_eq!(cpu.pc(), 0x1234);
}

#[test]
fn ei_delays_interrupt_by_one_instruction() {
    let (mut cpu, mut bus) = setup(&[0xED, 0x56, 0xFB, 0x00, 0x00]);
    cpu.step(&mut bus);
    bus.int = true;
    cpu.step(&mut bus); // EI
    assert_eq!(cpu.step(&mut bus), 4); // NOP executes, no interrupt yet
    assert_eq!(cpu.pc(), 4);
    assert_eq!(cpu.step(&mut bus), 13);
    assert_eq!(cpu.pc(), 0x38);
}

#[test]
fn interrupt_ignored_when_disabled() {
    let (mut cpu, mut bus) = setup(&[0x00, 0x00]);
    bus.int = true;
    assert_eq!(cpu.step(&mut bus), 4);
    assert_eq!(cpu.pc(), 1);
}

#[test]
fn halt_waits_for_int() {
    let (mut cpu, mut bus) = setup(&[0xED, 0x56, 0xFB, 0x76, 0x00]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert!(cpu.is_halted());
    for _ in 0..5 {
        assert_eq!(cpu.step(&mut bus), 4);
        assert!(cpu.is_halted());
    }
    bus.int = true;
    assert_eq!(cpu.step(&mut bus), 13);
    assert!(!cpu.is_halted());
    assert_eq!(bus.mem[0x7FFE], 0x04); // return after HALT
}

#[test]
fn nmi_jumps_to_66() {
    let (mut cpu, mut bus) = setup(&[0xFB, 0x00]);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    cpu.trigger_nmi();
    assert_eq!(cpu.step(&mut bus), 11);
    assert_eq!(cpu.pc(), 0x66);
    assert!(!cpu.regs().iff1);
    assert!(cpu.regs().iff2);
}

#[test]
fn reti_restores_iff1() {
    let (mut cpu, mut bus) = setup(&[0xED, 0x4D]);
    cpu.regs_mut().iff2 = true;
    bus.load(0x8000, &[0x10, 0x00]);
    assert_eq!(cpu.step(&mut bus), 14);
    assert_eq!(cpu.pc(), 0x0010);
    assert!(cpu.regs().iff1);
}

#[test]
fn state_roundtrip() {
    let (mut cpu, mut bus) = setup(&[0x3E, 0x42, 0xFB, 0x76]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    let mut w = StateWriter::new();
    cpu.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut other = Z80::new();
    let mut r = StateReader::new(&bytes);
    assert!(other.load_state(&mut r).is_ok());
    assert!(r.is_finished());
    assert_eq!(other.regs(), cpu.regs());
}
