//! Cycle counts and exact bus sequences per addressing mode.

use super::test_bus::{setup, step_cycles};

#[test]
fn immediate_and_implied_cycles() {
    let (mut cpu, mut bus) = setup(&[0xA9, 0x01, 0xEA, 0xAA]);
    assert_eq!(step_cycles(&mut cpu, &mut bus), 2);
    bus.clear_log();
    assert_eq!(step_cycles(&mut cpu, &mut bus), 2);
    // Implied: opcode fetch, then a dummy read of the byte at PC.
    assert_eq!(
        bus.trace(),
        vec![(0x0202, 0xEA, false), (0x0203, 0xAA, false)]
    );
}

#[test]
fn zero_page_x_wraps_with_dummy_read() {
    let (mut cpu, mut bus) = setup(&[0xB5, 0xF0]);
    cpu.registers_mut().x = 0x20;
    bus.mem[0x10] = 0x77;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 4);
    assert_eq!(cpu.registers().a, 0x77);
    assert_eq!(bus.log[2].addr, 0x00F0);
    assert_eq!(bus.log[3].addr, 0x0010);
}

#[test]
fn indirect_x_pointer_wraps_in_page_zero() {
    let (mut cpu, mut bus) = setup(&[0xA1, 0xFE]);
    cpu.registers_mut().x = 1;
    bus.mem[0xFF] = 0x34;
    bus.mem[0x00] = 0x12;
    bus.mem[0x1234] = 0x99;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 6);
    assert_eq!(cpu.registers().a, 0x99);
}

#[test]
fn indirect_y_page_cross_reads_unfixed_address_first() {
    let (mut cpu, mut bus) = setup(&[0xB1, 0x10]);
    bus.mem[0x10] = 0xF0;
    bus.mem[0x11] = 0x12;
    bus.mem[0x1310] = 0x5A;
    cpu.registers_mut().y = 0x20;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 6);
    let t = bus.trace();
    assert_eq!(&t[4..], &[(0x1210, 0x00, false), (0x1310, 0x5A, false)]);
}

#[test]
fn indirect_y_no_cross_is_five_cycles() {
    let (mut cpu, mut bus) = setup(&[0xB1, 0x10]);
    bus.mem[0x11] = 0x12;
    cpu.registers_mut().y = 0x20;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 5);
}

#[test]
fn absolute_x_read_cycles() {
    let (mut cpu, mut bus) = setup(&[0xBD, 0x00, 0x10, 0xBD, 0xFF, 0x10]);
    cpu.registers_mut().x = 1;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 4);
    assert_eq!(step_cycles(&mut cpu, &mut bus), 5);
}

#[test]
fn absolute_x_store_always_dummy_reads() {
    let (mut cpu, mut bus) = setup(&[0x9D, 0x00, 0x10]);
    cpu.registers_mut().x = 1;
    cpu.registers_mut().a = 0x42;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 5);
    let t = bus.trace();
    assert_eq!(&t[3..], &[(0x1001, 0x00, false), (0x1001, 0x42, true)]);
}

#[test]
fn read_modify_write_does_dummy_write() {
    let (mut cpu, mut bus) = setup(&[0xE6, 0x10]);
    bus.mem[0x10] = 0x41;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 5);
    let t = bus.trace();
    assert_eq!(
        &t[2..],
        &[(0x10, 0x41, false), (0x10, 0x41, true), (0x10, 0x42, true)]
    );
}

#[test]
fn absolute_x_rmw_takes_seven_cycles() {
    let (mut cpu, mut bus) = setup(&[0xFE, 0x00, 0x10]);
    assert_eq!(step_cycles(&mut cpu, &mut bus), 7);
}

#[test]
fn branch_cycles() {
    // BNE not taken, BNE taken, BEQ-style page cross.
    let (mut cpu, mut bus) = setup(&[0xD0, 0x05]);
    cpu.registers_mut().p |= 0x02;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 2);
    let (mut cpu, mut bus) = setup(&[0xD0, 0x05]);
    assert_eq!(step_cycles(&mut cpu, &mut bus), 3);
    assert_eq!(cpu.registers().pc, 0x0207);
    let (mut cpu, mut bus) = setup(&[0xD0, 0x7F]);
    cpu.registers_mut().pc = 0x02F0;
    bus.load(0x02F0, &[0xD0, 0x20]);
    assert_eq!(step_cycles(&mut cpu, &mut bus), 4);
    assert_eq!(cpu.registers().pc, 0x0312);
    let t = bus.trace();
    assert_eq!(t[2].0, 0x02F2);
    assert_eq!(t[3].0, 0x0212);
}

#[test]
fn jsr_rts_sequence() {
    let (mut cpu, mut bus) = setup(&[0x20, 0x00, 0x03]);
    bus.mem[0x0300] = 0x60;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 6);
    let t = bus.trace();
    assert_eq!(
        t,
        vec![
            (0x0200, 0x20, false),
            (0x0201, 0x00, false),
            (0x01FD, 0x00, false),
            (0x01FD, 0x02, true),
            (0x01FC, 0x02, true),
            (0x0202, 0x03, false),
        ]
    );
    bus.clear_log();
    assert_eq!(step_cycles(&mut cpu, &mut bus), 6);
    assert_eq!(
        bus.trace(),
        vec![
            (0x0300, 0x60, false),
            (0x0301, 0x00, false),
            (0x01FB, 0x00, false),
            (0x01FC, 0x02, false),
            (0x01FD, 0x02, false),
            (0x0202, 0x03, false),
        ]
    );
    assert_eq!(cpu.registers().pc, 0x0203);
    assert_eq!(cpu.registers().sp, 0xFD);
}

#[test]
fn pha_pla_sequences() {
    let (mut cpu, mut bus) = setup(&[0x48, 0x68]);
    cpu.registers_mut().a = 0x9C;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 3);
    assert_eq!(
        &bus.trace()[1..],
        &[(0x0201, 0x68, false), (0x01FD, 0x9C, true)]
    );
    bus.clear_log();
    cpu.registers_mut().a = 0;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 4);
    assert_eq!(
        &bus.trace()[1..],
        &[
            (0x0202, 0x00, false),
            (0x01FC, 0x00, false),
            (0x01FD, 0x9C, false)
        ]
    );
    assert_eq!(cpu.registers().a, 0x9C);
}

#[test]
fn php_pushes_break_and_unused_plp_ignores_them() {
    let (mut cpu, mut bus) = setup(&[0x08, 0x28]);
    cpu.step(&mut bus);
    assert_eq!(bus.mem[0x01FD], 0x34);
    bus.mem[0x01FD] = 0xFF;
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().p, 0xEF);
}

#[test]
fn jmp_indirect_page_wrap_bug() {
    let (mut cpu, mut bus) = setup(&[0x6C, 0xFF, 0x10]);
    bus.mem[0x10FF] = 0x34;
    bus.mem[0x1000] = 0x12;
    bus.mem[0x1100] = 0x99;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 5);
    assert_eq!(cpu.registers().pc, 0x1234);
}

#[test]
fn reset_sequence() {
    let (mut cpu, mut bus) = setup(&[]);
    let mut cpu2 = super::Cpu::new();
    cpu2.reset(&mut bus);
    assert_eq!(cpu2.cycles(), 7);
    assert_eq!(cpu2.registers().sp, 0xFD);
    assert_eq!(cpu2.registers().pc, 0x0200);
    assert_ne!(cpu2.registers().p & super::FLAG_I, 0);
    assert!(bus.log.iter().all(|a| !a.write));
    cpu.step(&mut bus);
}

#[test]
fn jammed_cpu_keeps_advancing_cycles() {
    let (mut cpu, mut bus) = setup(&[0x02]);
    assert_eq!(step_cycles(&mut cpu, &mut bus), 1);
    assert!(cpu.is_jammed());
    let pc = cpu.registers().pc;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 1);
    assert_eq!(step_cycles(&mut cpu, &mut bus), 1);
    assert_eq!(cpu.registers().pc, pc);
    assert_eq!(bus.log.last().map(|a| a.addr), Some(pc));
}

#[test]
fn save_state_round_trip() {
    use ninrust_core::state_format::{StateReader, StateWriter};
    let (mut cpu, mut bus) = setup(&[0xA9, 0x55]);
    cpu.step(&mut bus);
    let mut w = StateWriter::new();
    cpu.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut other = super::Cpu::new();
    other.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(other.registers(), cpu.registers());
    assert_eq!(other.cycles(), cpu.cycles());
    assert_eq!(other.is_jammed(), cpu.is_jammed());
}
