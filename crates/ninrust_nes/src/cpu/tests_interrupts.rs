//! BRK, IRQ, NMI, polling delays and hijacking.

use super::FLAG_I;
use super::test_bus::setup;

#[test]
fn brk_pushes_break_flag_and_uses_irq_vector() {
    let (mut cpu, mut bus) = setup(&[0x00, 0xEA]);
    cpu.step(&mut bus);
    assert_eq!(cpu.cycles(), 7);
    assert_eq!(bus.mem[0x01FD], 0x02);
    assert_eq!(bus.mem[0x01FC], 0x02);
    assert_eq!(bus.mem[0x01FB], 0x34);
    assert_eq!(cpu.registers().pc, 0x0400);
    assert_eq!(cpu.registers().sp, 0xFA);
    assert_ne!(cpu.registers().p & FLAG_I, 0);
}

#[test]
fn irq_pushes_clear_break_and_vectors() {
    let (mut cpu, mut bus) = setup(&[0x58, 0xEA, 0xEA]);
    cpu.step(&mut bus); // CLI
    cpu.step(&mut bus); // NOP; IRQ visible only now
    bus.set_lines(false, true);
    cpu.step(&mut bus); // NOP, polls IRQ
    let start = cpu.cycles();
    cpu.step(&mut bus);
    assert_eq!(cpu.cycles() - start, 7);
    assert_eq!(cpu.registers().pc, 0x0400);
    assert_eq!(bus.mem[0x01FB] & 0x30, 0x20);
    assert_eq!(bus.mem[0x01FD], 0x02);
    assert_eq!(bus.mem[0x01FC], 0x03);
}

#[test]
fn nmi_takes_priority_and_is_acknowledged() {
    let (mut cpu, mut bus) = setup(&[0xEA, 0xEA]);
    bus.set_lines(true, true);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().pc, 0x0300);
    assert_eq!(bus.acks, 1);
}

#[test]
fn masked_irq_is_ignored() {
    let (mut cpu, mut bus) = setup(&[0xEA, 0xEA]);
    bus.set_lines(false, true);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().pc, 0x0202);
}

#[test]
fn cli_delays_irq_by_one_instruction() {
    let (mut cpu, mut bus) = setup(&[0x58, 0xEA, 0xEA]);
    bus.set_lines(false, true);
    cpu.step(&mut bus); // CLI
    assert_eq!(cpu.registers().pc, 0x0201);
    cpu.step(&mut bus); // NOP runs before the IRQ
    assert_eq!(cpu.registers().pc, 0x0202);
    cpu.step(&mut bus); // interrupt sequence
    assert_eq!(cpu.registers().pc, 0x0400);
    assert_eq!(bus.mem[0x01FC], 0x02);
}

#[test]
fn rti_does_not_delay_irq() {
    let (mut cpu, mut bus) = setup(&[0x40, 0xEA]);
    cpu.registers_mut().sp = 0xFA;
    bus.load(0x01FB, &[0x00, 0x00, 0x03]);
    bus.set_lines(false, true);
    cpu.step(&mut bus); // RTI clears I, IRQ taken right after
    assert_eq!(cpu.registers().pc, 0x0300);
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().pc, 0x0400);
}

#[test]
fn nmi_hijacks_brk() {
    let (mut cpu, mut bus) = setup(&[0x00, 0x00]);
    // Raised during cycle 4 (visible to polling after cycle 5, before vector).
    bus.schedule_lines(4, true, false);
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().pc, 0x0300);
    assert_eq!(bus.mem[0x01FB] & 0x30, 0x30, "B flag is still pushed");
    assert_eq!(bus.acks, 1);
}

#[test]
fn nmi_edge_during_instruction_taken_next() {
    let (mut cpu, mut bus) = setup(&[0xEA, 0xEA, 0xEA]);
    // Cycle 1 of the second NOP is cycle 3; raise during cycle 3: the poll
    // after cycle 4 (last) sees the lines from before cycle 4.
    bus.schedule_lines(3, true, false);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().pc, 0x0202);
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().pc, 0x0300);
}

#[test]
fn taken_branch_without_cross_polls_early() {
    // NMI raised during the branch's last cycle is too late for the early
    // poll, so one more instruction runs first.
    let (mut cpu, mut bus) = setup(&[0xD0, 0x00, 0xEA, 0xEA]);
    bus.schedule_lines(3, true, false);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().pc, 0x0203, "NOP ran before the NMI");
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().pc, 0x0300);
}

#[test]
fn nmi_raised_late_in_brk_waits_for_the_first_handler_instruction() {
    let (mut cpu, mut bus) = setup(&[0x00, 0x00]);
    bus.load(0x0400, &[0xEA, 0xEA]);
    // Raised during the last-but-one cycle: too late to hijack, but visible to
    // an end-of-BRK poll, which the interrupt entry does not do.
    bus.schedule_lines(6, true, false);
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().pc, 0x0400);
    assert_eq!(bus.acks, 0);
    cpu.step(&mut bus); // first handler instruction runs
    assert_eq!(cpu.registers().pc, 0x0401);
    cpu.step(&mut bus); // now the NMI sequence
    assert_eq!(cpu.registers().pc, 0x0300);
    assert_eq!(bus.acks, 1);
}
