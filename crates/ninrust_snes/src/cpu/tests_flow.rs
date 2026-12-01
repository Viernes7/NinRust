//! Control flow, stack and interrupt tests.

use super::tests_support::setup;

#[test]
fn mvn_copies_until_c_wraps() {
    let (mut cpu, mut bus) = setup(&[0x54, 0x02, 0x01], true);
    let mut r = *cpu.regs();
    r.a = 2;
    r.x = 0x1000;
    r.y = 0x2000;
    r.p = 0;
    cpu.set_regs(r);
    bus.load(0x01_1000, &[1, 2, 3]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert_eq!(&bus.mem[0x02_2000..0x02_2003], &[1, 2, 3]);
    assert_eq!(cpu.regs().a, 0xFFFF);
    assert_eq!(cpu.regs().pc, 0x8003);
    assert_eq!(cpu.regs().db, 2);
}

#[test]
fn mvp_copies_downwards() {
    let (mut cpu, mut bus) = setup(&[0x44, 0x00, 0x00], true);
    let mut r = *cpu.regs();
    r.a = 1;
    r.x = 0x1001;
    r.y = 0x2001;
    r.p = 0;
    cpu.set_regs(r);
    bus.load(0x1000, &[9, 8]);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(&bus.mem[0x2000..0x2002], &[9, 8]);
}

#[test]
fn brk_rti_emulation() {
    let (mut cpu, mut bus) = setup(&[0x00, 0xEA], false);
    bus.load(0xFFFE, &[0x00, 0x90]);
    bus.load(0x9000, &[0x40]);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().pc, 0x9000);
    assert_eq!(bus.log.len(), 7);
    assert_eq!(bus.mem[0x1FD] & 0x10, 0x10);
    bus.log.clear();
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().pc, 0x8002);
    assert_eq!(bus.log.len(), 6);
}

#[test]
fn brk_rti_native_pushes_bank() {
    let (mut cpu, mut bus) = setup(&[0x00, 0x00], true);
    let mut r = *cpu.regs();
    r.pb = 0;
    r.s = 0x01FF;
    cpu.set_regs(r);
    bus.load(0xFFE6, &[0x00, 0x90]);
    bus.load(0x9000, &[0x40]);
    cpu.step(&mut bus);
    assert_eq!(bus.log.len(), 8);
    assert_eq!(cpu.regs().s, 0x01FB);
    bus.log.clear();
    cpu.step(&mut bus);
    assert_eq!(bus.log.len(), 7);
    assert_eq!(cpu.regs().pc, 0x8002);
}

#[test]
fn nmi_wakes_wai_and_irq_wakes_without_jump_when_masked() {
    let (mut cpu, mut bus) = setup(&[0xCB, 0xEA], false);
    bus.load(0xFFFA, &[0x00, 0xA0]);
    cpu.step(&mut bus);
    assert!(cpu.waiting());
    cpu.step(&mut bus);
    assert!(cpu.waiting());
    bus.nmi = true;
    cpu.step(&mut bus);
    assert!(!cpu.waiting());
    assert_eq!(cpu.regs().pc, 0xA000);

    let (mut cpu, mut bus) = setup(&[0xCB, 0xEA], false);
    cpu.step(&mut bus);
    bus.irq = true;
    cpu.step(&mut bus);
    assert!(!cpu.waiting());
    assert_eq!(cpu.regs().pc, 0x8002);
}

#[test]
fn jml_indirect_long() {
    let (mut cpu, mut bus) = setup(&[0xDC, 0x00, 0x20], true);
    bus.load(0x2000, &[0x34, 0x12, 0x05]);
    cpu.step(&mut bus);
    assert_eq!((cpu.regs().pb, cpu.regs().pc), (5, 0x1234));
    assert_eq!(bus.log.len(), 6);
}

#[test]
fn pea_pei_per() {
    let prog = [0xF4, 0x34, 0x12, 0xD4, 0x10, 0x62, 0x05, 0x00];
    let (mut cpu, mut bus) = setup(&prog, true);
    let mut r = *cpu.regs();
    r.s = 0x01FF;
    cpu.set_regs(r);
    bus.load(0x10, &[0xCD, 0xAB]);
    cpu.step(&mut bus);
    assert_eq!(&bus.mem[0x1FE..0x200], &[0x34, 0x12]);
    cpu.step(&mut bus);
    assert_eq!(&bus.mem[0x1FC..0x1FE], &[0xCD, 0xAB]);
    cpu.step(&mut bus);
    // PER: PC after the instruction ($8008) + 5.
    assert_eq!(&bus.mem[0x1FA..0x1FC], &[0x0D, 0x80]);
    assert_eq!(cpu.regs().s, 0x01F9);
}

#[test]
fn branch_cycles() {
    let (mut cpu, mut bus) = setup(&[0xD0, 0x10], false);
    cpu.step(&mut bus);
    assert_eq!(bus.log.len(), 3);
    let (mut cpu, mut bus) = setup(&[0xD0, 0x7F], false);
    let mut r = *cpu.regs();
    r.pc = 0x80F0;
    cpu.set_regs(r);
    bus.load(0x80F0, &[0xD0, 0x7F]);
    cpu.step(&mut bus);
    assert_eq!(bus.log.len(), 4);
}

#[test]
fn save_state_roundtrip() {
    use ninrust_core::state_format::{StateReader, StateWriter};
    let (mut cpu, _bus) = setup(&[], true);
    cpu.waiting = true;
    let mut w = StateWriter::new();
    cpu.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut other = super::Cpu::new();
    assert!(other.load_state(&mut StateReader::new(&bytes)).is_ok());
    assert_eq!(other.regs(), cpu.regs());
    assert!(other.waiting());
}
