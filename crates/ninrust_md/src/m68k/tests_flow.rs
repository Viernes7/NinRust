//! Tests for control flow, exceptions and interrupts.

use super::test_bus::setup;

#[test]
fn bcc_dbcc_scc() {
    // BEQ.B +4 not taken, then DBRA D0 loop, then SEQ D2.
    let (mut cpu, mut bus) = setup(&[0x6704, 0x4E71, 0x51C8, 0xFFFC]);
    assert_eq!(cpu.step(&mut bus), 8);
    assert_eq!(cpu.pc(), 0x1002);
    cpu.step(&mut bus);
    cpu.set_d(0, 1);
    assert_eq!(cpu.step(&mut bus), 10);
    assert_eq!(cpu.pc(), 0x1002);
    cpu.step(&mut bus);
    assert_eq!(cpu.step(&mut bus), 14);
    assert_eq!(cpu.d(0) & 0xFFFF, 0xFFFF);
    assert_eq!(cpu.pc(), 0x1008);
    let (mut cpu, mut bus) = setup(&[0x57C2]);
    cpu.set_sr(0x2004);
    assert_eq!(cpu.step(&mut bus), 6);
    assert_eq!(cpu.d(2) & 0xFF, 0xFF);
}

#[test]
fn jsr_rts_and_rte() {
    let (mut cpu, mut bus) = setup(&[0x4E90]);
    cpu.set_a(0, 0x2000);
    bus.load_words(0x2000, &[0x4E75]);
    assert_eq!(cpu.step(&mut bus), 16);
    assert_eq!(cpu.pc(), 0x2000);
    assert_eq!(bus.get32(cpu.a(7)), 0x1002);
    assert_eq!(cpu.step(&mut bus), 16);
    assert_eq!(cpu.pc(), 0x1002);
    bus.load_words(0x1002, &[0x4E73]);
    cpu.set_a(7, 0x7000);
    bus.put16(0x7000, 0x0005);
    bus.put32(0x7002, 0x3000);
    cpu.step(&mut bus);
    assert_eq!(cpu.pc(), 0x3000);
    assert_eq!(cpu.sr(), 0x0005);
}

#[test]
fn movem_predecrement_and_restore() {
    let (mut cpu, mut bus) = setup(&[0x48E7, 0xC000, 0x4CDF, 0x0003]);
    cpu.set_d(0, 0x11);
    cpu.set_d(1, 0x22);
    let sp = cpu.a(7);
    assert_eq!(cpu.step(&mut bus), 8 + 16);
    assert_eq!(cpu.a(7), sp - 8);
    assert_eq!(bus.get32(sp - 4), 0x22);
    assert_eq!(bus.get32(sp - 8), 0x11);
    cpu.set_d(0, 0);
    cpu.set_d(1, 0);
    cpu.step(&mut bus);
    assert_eq!((cpu.d(0), cpu.d(1), cpu.a(7)), (0x11, 0x22, sp));
}

#[test]
fn trap_enters_vector_in_supervisor_mode() {
    let (mut cpu, mut bus) = setup(&[0x4E42]);
    cpu.set_sr(0x0000);
    assert_eq!(cpu.step(&mut bus), 34);
    assert_eq!(cpu.pc(), 0x4000);
    assert_eq!(cpu.sr() & 0x2000, 0x2000);
    assert_eq!(bus.get16(cpu.ssp()), 0x0000);
    assert_eq!(bus.get32(cpu.ssp() + 2), 0x1002);
}

#[test]
fn privilege_violation_in_user_mode() {
    let (mut cpu, mut bus) = setup(&[0x46FC, 0x2700]);
    cpu.set_sr(0x0000);
    bus.put32(8 * 4, 0x5000);
    cpu.step(&mut bus);
    assert_eq!(cpu.pc(), 0x5000);
    assert_eq!(bus.get32(cpu.ssp() + 2), 0x1000);
}

#[test]
fn address_error_on_odd_word_access() {
    let (mut cpu, mut bus) = setup(&[0x3010]);
    cpu.set_a(0, 0x2001);
    bus.put32(3 * 4, 0x6000);
    cpu.step(&mut bus);
    assert_eq!(cpu.pc(), 0x6000);
    assert_eq!(cpu.ssp(), 0x8000 - 14);
    assert_eq!(bus.get32(cpu.ssp() + 2), 0x2001);
}

#[test]
fn interrupt_respects_mask_and_vectors() {
    let (mut cpu, mut bus) = setup(&[0x4E71, 0x4E71]);
    cpu.set_sr(0x2300);
    bus.irq = 3;
    assert_eq!(cpu.step(&mut bus), 4);
    assert!(bus.acks.is_empty());
    bus.irq = 4;
    bus.put32((24 + 4) * 4, 0x7000);
    assert_eq!(cpu.step(&mut bus), 44);
    assert_eq!(bus.acks, vec![4]);
    assert_eq!(cpu.pc(), 0x7000);
    assert_eq!((cpu.sr() >> 8) & 7, 4);
}

#[test]
fn stop_waits_for_interrupt() {
    let (mut cpu, mut bus) = setup(&[0x4E72, 0x2000, 0x4E71]);
    cpu.step(&mut bus);
    assert!(cpu.is_stopped());
    assert_eq!(cpu.sr(), 0x2000);
    assert_eq!(cpu.step(&mut bus), 4);
    assert_eq!(cpu.pc(), 0x1004);
    bus.irq = 2;
    bus.put32((24 + 2) * 4, 0x5000);
    cpu.step(&mut bus);
    assert!(!cpu.is_stopped());
    assert_eq!(cpu.pc(), 0x5000);
}

#[test]
fn line_ops_as_branch_mode() {
    // Default: A6F6 is a Line-A exception (vector 10 at 0x28 -> 0x4000).
    let (mut cpu, mut bus) = setup(&[0xA6F6]);
    cpu.step(&mut bus);
    assert_eq!(cpu.pc(), 0x4000);
    // Compatibility mode: A6F6 is BNE.S -10 (taken with Z clear) and F6F6 likewise.
    for op in [0xA6F6u16, 0xF6F6] {
        let (mut cpu, mut bus) = setup(&[0x4E71, 0x4E71, 0x4E71, 0x4E71, 0x4E71, op]);
        cpu.set_line_ops_as_branch(true);
        cpu.set_pc(0x100A);
        assert_eq!(cpu.step(&mut bus), 10);
        assert_eq!(cpu.pc(), 0x1002);
        // With Z set the branch falls through like BNE.
        let (mut cpu, mut bus) = setup(&[op]);
        cpu.set_line_ops_as_branch(true);
        cpu.set_sr(0x2004);
        assert_eq!(cpu.step(&mut bus), 8);
        assert_eq!(cpu.pc(), 0x1002);
    }
}
