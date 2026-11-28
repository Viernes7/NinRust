use super::super::psr::{FLAG_C, FLAG_N, FLAG_V, FLAG_Z};
use super::super::test_bus::{TestBus, run};
use super::super::{Cpu, CpuBus};

/// Thumb CPU in System mode at address 0 with halfwords loaded there.
pub(super) fn tsetup(ops: &[u16]) -> (Cpu, TestBus) {
    let mut bus = TestBus::new();
    for (i, w) in ops.iter().enumerate() {
        bus.write16(2 * i as u32, *w, super::super::Access::Seq);
    }
    let mut cpu = Cpu::new();
    cpu.set_cpsr(0x1F);
    cpu.set_pc_thumb(0);
    (cpu, bus)
}

#[test]
fn lsl_imm_sets_carry() {
    let (mut cpu, mut bus) = tsetup(&[0x0041]); // LSL r1,r0,#1
    cpu.set_reg(0, 0x8000_0001);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(1), 2);
    assert_ne!(cpu.cpsr() & FLAG_C, 0);
}

#[test]
fn lsr_zero_means_32() {
    let (mut cpu, mut bus) = tsetup(&[0x0801]); // LSR r1,r0,#0
    cpu.set_reg(0, 0x8000_0000);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(1), 0);
    assert_ne!(cpu.cpsr() & FLAG_C, 0);
    assert_ne!(cpu.cpsr() & FLAG_Z, 0);
}

#[test]
fn asr_zero_means_32() {
    let (mut cpu, mut bus) = tsetup(&[0x1001]); // ASR r1,r0,#0
    cpu.set_reg(0, 0x8000_0000);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(1), 0xFFFF_FFFF);
    assert_ne!(cpu.cpsr() & FLAG_N, 0);
}

#[test]
fn add_sub_flags() {
    // ADD r2,r0,r1 ; SUB r3,r0,#1
    let (mut cpu, mut bus) = tsetup(&[0x1842, 0x1E43]);
    cpu.set_reg(0, 0x7FFF_FFFF);
    cpu.set_reg(1, 1);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(2), 0x8000_0000);
    assert_ne!(cpu.cpsr() & FLAG_V, 0);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(3), 0x7FFF_FFFE);
    assert_ne!(cpu.cpsr() & FLAG_C, 0);
}

#[test]
fn imm8_ops() {
    // MOV r0,#5 ; ADD r0,#3 ; CMP r0,#8 ; SUB r0,#9
    let (mut cpu, mut bus) = tsetup(&[0x2005, 0x3003, 0x2808, 0x3809]);
    run(&mut cpu, &mut bus, 3);
    assert_eq!(cpu.reg(0), 8);
    assert_ne!(cpu.cpsr() & FLAG_Z, 0);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(0), 0xFFFF_FFFF);
    assert_ne!(cpu.cpsr() & FLAG_N, 0);
}

#[test]
fn alu_neg_mvn_bic_and_shift_cycles() {
    // NEG r1,r0 ; MVN r2,r0 ; BIC r3,r0 ; LSL r4,r0
    let (mut cpu, mut bus) = tsetup(&[0x4241, 0x43C2, 0x4383, 0x4084]);
    cpu.set_reg(0, 4);
    cpu.set_reg(3, 7);
    cpu.set_reg(4, 1);
    run(&mut cpu, &mut bus, 3);
    assert_eq!(cpu.reg(1), 0xFFFF_FFFC);
    assert_eq!(cpu.reg(2), 0xFFFF_FFFB);
    assert_eq!(cpu.reg(3), 3);
    bus.reset_counters();
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(4), 16);
    assert_eq!(bus.i, 1);
}

#[test]
fn mul_and_ror() {
    // MUL r1,r0 ; ROR r2,r0
    let (mut cpu, mut bus) = tsetup(&[0x4341, 0x41C2]);
    cpu.set_reg(0, 3);
    cpu.set_reg(1, 5);
    cpu.set_reg(2, 0x11);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(1), 15);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(2), 0x2000_0002);
}

#[test]
fn adc_sbc_carry() {
    // ADC r1,r0 ; SBC r2,r0
    let (mut cpu, mut bus) = tsetup(&[0x4141, 0x4182]);
    cpu.set_cpsr(0x1F | FLAG_C);
    cpu.set_pc_thumb(0);
    cpu.set_reg(0, 1);
    cpu.set_reg(1, 1);
    cpu.set_reg(2, 5);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(cpu.reg(1), 3);
    assert_eq!(cpu.reg(2), 3);
}

#[test]
fn hi_reg_ops() {
    // MOV r8,r0 ; ADD r0,r8 ; CMP r0,r8
    let (mut cpu, mut bus) = tsetup(&[0x4680, 0x4440, 0x4540]);
    cpu.set_reg(0, 6);
    run(&mut cpu, &mut bus, 3);
    assert_eq!(cpu.reg(8), 6);
    assert_eq!(cpu.reg(0), 12);
    assert_eq!(cpu.cpsr() & FLAG_Z, 0);
}

#[test]
fn mov_pc_branches_aligned() {
    // MOV pc,r0
    let (mut cpu, mut bus) = tsetup(&[0x4687]);
    cpu.set_reg(0, 0x103);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.pc(), 0x102);
    assert!(cpu.in_thumb());
}

#[test]
fn bx_switches_state_both_ways() {
    // BX r0 -> ARM at 0x100 which holds BX r1 (0xE12FFF11) -> Thumb 0x200
    let (mut cpu, mut bus) = tsetup(&[0x4700]);
    bus.put32(0x100, 0xE12F_FF11);
    cpu.set_reg(0, 0x100);
    cpu.set_reg(1, 0x201);
    run(&mut cpu, &mut bus, 1);
    assert!(!cpu.in_thumb());
    assert_eq!(cpu.pc(), 0x100);
    run(&mut cpu, &mut bus, 1);
    assert!(cpu.in_thumb());
    assert_eq!(cpu.pc(), 0x200);
}

#[test]
fn bx_pc_goes_to_arm_word_aligned() {
    let (mut cpu, mut bus) = tsetup(&[0x46C0, 0x4778]); // NOP ; BX pc
    run(&mut cpu, &mut bus, 2);
    assert!(!cpu.in_thumb());
    assert_eq!(cpu.pc(), 4);
}
