use super::super::StepResult;
use super::super::psr::FLAG_Z;
use super::super::test_bus::run;
use super::tests_alu::tsetup;

#[test]
fn cond_branch_timing() {
    // BEQ +4 (not taken then taken)
    let (mut cpu, mut bus) = tsetup(&[0xD002, 0xD002]);
    run(&mut cpu, &mut bus, 1); // prime pipeline
    bus.reset_counters();
    cpu.set_pc_thumb(0);
    cpu.step(&mut bus); // refill included
    let (n0, s0) = (bus.n, bus.s);
    assert_eq!((n0, s0), (1, 2)); // refill N+S, fetch S; not taken
    assert_eq!(cpu.pc(), 2);
    cpu.set_cpsr(cpu.cpsr() | FLAG_Z);
    bus.reset_counters();
    cpu.step(&mut bus); // taken: 1S fetch now, N+S refill on the next step
    assert_eq!((bus.n, bus.s), (0, 1));
    assert_eq!(cpu.pc(), 2 + 4 + 4);
    bus.reset_counters();
    cpu.step(&mut bus);
    assert_eq!((bus.n, bus.s), (1, 2));
}

#[test]
fn cond_0xe_undefined() {
    let (mut cpu, mut bus) = tsetup(&[0xDE00]);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.cpsr() & 0x1F, 0x1B);
}

#[test]
fn swi_hle_returns_comment() {
    let (mut cpu, mut bus) = tsetup(&[0xDF2A]);
    assert_eq!(cpu.step(&mut bus), StepResult::Swi(0x2A));
    assert_eq!(cpu.pc(), 2);
}

#[test]
fn swi_exception_lr() {
    let (mut cpu, mut bus) = tsetup(&[0x46C0, 0xDF05]);
    cpu.set_hle_swi(false);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(cpu.cpsr() & 0x1F, 0x13);
    assert_eq!(cpu.reg(14), 4);
    assert!(!cpu.in_thumb());
    assert_eq!(cpu.pc(), 8);
}

#[test]
fn unconditional_branch_backwards() {
    // NOP ; B -6 -> to address 0 (pc=2+4=6, off -6)
    let (mut cpu, mut bus) = tsetup(&[0x46C0, 0xE7FD]);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(cpu.pc(), 0);
}

#[test]
fn bl_pair() {
    // BL +0x1000 (hi=1, lo=0x800) at 0
    let (mut cpu, mut bus) = tsetup(&[0xF001, 0xF800]);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(cpu.reg(14), 4 | 1);
    assert_eq!(cpu.pc(), 4 + 0x1000);
    assert!(cpu.in_thumb());
}
