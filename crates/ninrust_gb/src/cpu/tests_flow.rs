//! Control flow, interrupts, HALT and save-state tests.

use super::Cpu;
use super::test_bus::{ORG, setup, step_cycles};
use ninrust_core::{StateReader, StateWriter};

#[test]
fn call_ret_round_trip() {
    let (mut cpu, mut bus) = setup(&[0xCD, 0x00, 0xC1]);
    bus.mem[0xC100] = 0xC9;
    step_cycles(&mut cpu, &mut bus);
    assert_eq!(cpu.regs.pc, 0xC100);
    assert_eq!(cpu.regs.sp, 0xCFFE);
    assert_eq!((bus.mem[0xCFFF], bus.mem[0xCFFE]), (0xC0, 0x03));
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.pc, cpu.regs.sp), (0xC003, 0xD000));
}

#[test]
fn rst_vectors() {
    for y in 0..8u8 {
        let (mut cpu, mut bus) = setup(&[0xC7 | (y << 3)]);
        step_cycles(&mut cpu, &mut bus);
        assert_eq!(cpu.regs.pc, u16::from(y) * 8);
        assert_eq!((bus.mem[0xCFFF], bus.mem[0xCFFE]), (0xC0, 0x01));
    }
}

#[test]
fn jr_negative_and_conditionals() {
    let (mut cpu, mut bus) = setup(&[0x00, 0x18, 0xFD]);
    step_cycles(&mut cpu, &mut bus);
    step_cycles(&mut cpu, &mut bus);
    assert_eq!(cpu.regs.pc, ORG);
    let (mut cpu, mut bus) = setup(&[0xCA, 0x00, 0xC1]);
    step_cycles(&mut cpu, &mut bus);
    assert_eq!(cpu.regs.pc, ORG + 3);
    let (mut cpu, mut bus) = setup(&[0xCA, 0x00, 0xC1]);
    cpu.regs.f = 0x80;
    step_cycles(&mut cpu, &mut bus);
    assert_eq!(cpu.regs.pc, 0xC100);
}

#[test]
fn push_pop_af_masks_flags() {
    let (mut cpu, mut bus) = setup(&[0xC5, 0xF1]);
    cpu.regs.set_bc(0x12FF);
    step_cycles(&mut cpu, &mut bus);
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.a, cpu.regs.f), (0x12, 0xF0));
}

#[test]
fn interrupt_dispatch() {
    let (mut cpu, mut bus) = setup(&[0x00]);
    cpu.ime = true;
    bus.ie = 0x1F;
    bus.if_ = 0b0_0110; // STAT and TIMER; STAT wins
    assert_eq!(step_cycles(&mut cpu, &mut bus), 5);
    assert_eq!(cpu.regs.pc, 0x0048);
    assert!(!cpu.ime());
    assert_eq!(bus.if_, 0b0_0100);
    assert_eq!((bus.mem[0xCFFF], bus.mem[0xCFFE]), (0xC0, 0x00));
    assert_eq!(cpu.regs.sp, 0xCFFE);
}

#[test]
fn ei_delay_di_cancel_reti() {
    let (mut cpu, mut bus) = setup(&[0xFB, 0x00, 0x00]);
    bus.ie = 1;
    bus.if_ = 1;
    step_cycles(&mut cpu, &mut bus); // EI
    assert!(!cpu.ime());
    assert_eq!(step_cycles(&mut cpu, &mut bus), 1); // NOP runs, no dispatch yet
    assert!(cpu.ime());
    assert_eq!(step_cycles(&mut cpu, &mut bus), 5);
    assert_eq!(cpu.regs.pc, 0x0040);

    let (mut cpu, mut bus) = setup(&[0xFB, 0xF3, 0x00]);
    bus.ie = 1;
    bus.if_ = 1;
    for _ in 0..3 {
        step_cycles(&mut cpu, &mut bus);
    }
    assert!(!cpu.ime());
    assert_eq!(cpu.regs.pc, ORG + 3);

    let (mut cpu, mut bus) = setup(&[0xD9]);
    bus.mem[0xD000] = 0x34;
    bus.mem[0xD001] = 0x12;
    step_cycles(&mut cpu, &mut bus);
    assert!(cpu.ime());
    assert_eq!(cpu.regs.pc, 0x1234);
}

#[test]
fn halt_wakes_without_dispatch_when_ime_off() {
    let (mut cpu, mut bus) = setup(&[0x76, 0x3C]);
    cpu.regs.a = 0;
    step_cycles(&mut cpu, &mut bus);
    assert!(cpu.is_halted());
    assert_eq!(step_cycles(&mut cpu, &mut bus), 1);
    assert!(cpu.is_halted());
    bus.ie = 4;
    bus.if_ = 4;
    step_cycles(&mut cpu, &mut bus);
    assert!(!cpu.is_halted());
    assert_eq!((cpu.regs.a, cpu.regs.pc), (1, ORG + 2));
    assert_eq!(bus.if_, 4);
}

#[test]
fn halt_bug_repeats_next_byte() {
    let (mut cpu, mut bus) = setup(&[0x76, 0x3C, 0x00]);
    bus.ie = 1;
    bus.if_ = 1;
    step_cycles(&mut cpu, &mut bus);
    assert!(!cpu.is_halted());
    step_cycles(&mut cpu, &mut bus);
    step_cycles(&mut cpu, &mut bus);
    assert_eq!(cpu.regs.a, 0x01 + 2);
    assert_eq!(cpu.regs.pc, ORG + 2);
}

#[test]
fn ei_halt_with_pending_interrupt_returns_to_halt() {
    // EI; HALT; INC A with VBlank already pending: no HALT bug, the handler
    // runs and returns to the HALT opcode, which then halts normally.
    let (mut cpu, mut bus) = setup(&[0xFB, 0x76, 0x3C]);
    bus.mem[0x40] = 0xD9;
    bus.ie = 1;
    bus.if_ = 1;
    cpu.regs.a = 0;
    step_cycles(&mut cpu, &mut bus);
    step_cycles(&mut cpu, &mut bus);
    assert!(cpu.ime());
    assert!(!cpu.is_halted());
    assert_eq!(cpu.regs.pc, ORG + 1);
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.pc, cpu.regs.a, bus.if_), (0x0040, 0, 0));
    step_cycles(&mut cpu, &mut bus);
    assert_eq!(cpu.regs.pc, ORG + 1);
    step_cycles(&mut cpu, &mut bus);
    assert!(cpu.is_halted());
    assert_eq!(cpu.regs.a, 0);
}

#[test]
fn illegal_opcode_locks() {
    let (mut cpu, mut bus) = setup(&[0xD3, 0x00]);
    step_cycles(&mut cpu, &mut bus);
    assert!(cpu.is_locked());
    let pc = cpu.regs.pc;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 1);
    assert_eq!(cpu.regs.pc, pc);
}

#[test]
fn save_state_round_trip() {
    let (mut cpu, mut bus) = setup(&[0x76]);
    cpu.regs.a = 0x42;
    cpu.regs.f = 0xA0;
    cpu.ime = true;
    step_cycles(&mut cpu, &mut bus);
    let mut w = StateWriter::new();
    cpu.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut restored = Cpu::new();
    let mut r = StateReader::new(&bytes);
    restored.load_state(&mut r).unwrap();
    assert_eq!(restored.regs, cpu.regs);
    assert_eq!(restored.ime(), cpu.ime());
    assert_eq!(restored.is_halted(), cpu.is_halted());
    assert!(r.is_finished());
}
