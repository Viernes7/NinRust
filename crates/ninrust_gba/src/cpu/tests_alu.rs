use super::psr::{FLAG_C, FLAG_N, FLAG_V, FLAG_Z, condition_passed};
use super::shifter::{ASR, LSL, LSR, shift_imm, shift_reg};
use super::test_bus::{dp, imm, run, setup};

fn flags(cpu: &super::Cpu) -> u32 {
    cpu.cpsr() & (FLAG_N | FLAG_Z | FLAG_C | FLAG_V)
}

#[test]
fn adds_overflow() {
    let (mut cpu, mut bus) = setup(&[dp(4, 1, 0, 2, 1)]);
    cpu.set_reg(0, 0x7FFF_FFFF);
    cpu.set_reg(1, 1);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(2), 0x8000_0000);
    assert_eq!(flags(&cpu), FLAG_N | FLAG_V);
}

#[test]
fn adds_carry_zero() {
    let (mut cpu, mut bus) = setup(&[dp(4, 1, 0, 2, 1)]);
    cpu.set_reg(0, 0xFFFF_FFFF);
    cpu.set_reg(1, 1);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(2), 0);
    assert_eq!(flags(&cpu), FLAG_Z | FLAG_C);
}

#[test]
fn subs_overflow_and_no_borrow() {
    let (mut cpu, mut bus) = setup(&[dp(2, 1, 0, 2, 1)]);
    cpu.set_reg(0, 0x8000_0000);
    cpu.set_reg(1, 1);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(2), 0x7FFF_FFFF);
    assert_eq!(flags(&cpu), FLAG_C | FLAG_V);
}

#[test]
fn adcs_and_sbcs() {
    let (mut cpu, mut bus) = setup(&[dp(5, 1, 0, 2, 1)]);
    cpu.set_cpsr(0x1F | FLAG_C);
    cpu.set_reg(0, 0xFFFF_FFFF);
    cpu.set_reg(1, 0);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(2), 0);
    assert_eq!(flags(&cpu), FLAG_Z | FLAG_C);

    let (mut cpu, mut bus) = setup(&[dp(6, 1, 0, 2, 1)]);
    cpu.set_reg(0, 5);
    cpu.set_reg(1, 5);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(2), 0xFFFF_FFFF);
    assert_eq!(flags(&cpu), FLAG_N);
}

#[test]
fn rotated_immediate_carry() {
    let (mut cpu, mut bus) = setup(&[dp(13, 1, 0, 0, imm(1, 2)), dp(13, 1, 0, 1, imm(0, 1))]);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(0), 0x8000_0000);
    assert_eq!(flags(&cpu), FLAG_N | FLAG_C);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(flags(&cpu), FLAG_C, "rotate 0 keeps carry");
}

#[test]
fn shifter_special_cases() {
    assert_eq!(shift_imm(LSL, 0x8000_0001, 0, true), (0x8000_0001, true));
    assert_eq!(shift_imm(LSR, 0x8000_0000, 0, false), (0, true));
    assert_eq!(shift_imm(ASR, 0x8000_0000, 0, false), (0xFFFF_FFFF, true));
    assert_eq!(shift_imm(3, 3, 0, true), (0x8000_0001, true));
    assert_eq!(shift_imm(3, 0x10, 4, false), (1, false));
    assert_eq!(shift_reg(LSL, 5, 0, true), (5, true));
    assert_eq!(shift_reg(LSL, 3, 32, false), (0, true));
    assert_eq!(shift_reg(LSL, 3, 33, true), (0, false));
    assert_eq!(shift_reg(LSR, 0x8000_0000, 32, false), (0, true));
    assert_eq!(shift_reg(LSR, 0x8000_0000, 40, true), (0, false));
    assert_eq!(shift_reg(ASR, 0x8000_0000, 40, false), (0xFFFF_FFFF, true));
    assert_eq!(shift_reg(ASR, 0x4000_0000, 40, true), (0, false));
    assert_eq!(shift_reg(3, 0x8000_0001, 32, false), (0x8000_0001, true));
    assert_eq!(shift_reg(3, 0x8000_0001, 36, false), (0x1800_0000, false));
}

#[test]
fn register_shift_reads_pc_plus_12_and_costs_idle() {
    // MOV r0, r15, LSL r2 (r2 = 0) at address 0.
    let (mut cpu, mut bus) = setup(&[dp(13, 0, 0, 0, 15 | 1 << 4 | 2 << 8)]);
    cpu.set_reg(2, 0);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(0), 12);
    assert_eq!(bus.i, 1);
}

#[test]
fn conditions() {
    let cases = [
        (0, FLAG_Z, true),
        (1, FLAG_Z, false),
        (2, FLAG_C, true),
        (3, FLAG_C, false),
        (4, FLAG_N, true),
        (5, FLAG_N, false),
        (6, FLAG_V, true),
        (7, FLAG_V, false),
        (8, FLAG_C, true),
        (8, FLAG_C | FLAG_Z, false),
        (9, FLAG_Z, true),
        (10, FLAG_N | FLAG_V, true),
        (11, FLAG_N, true),
        (12, 0, true),
        (12, FLAG_Z, false),
        (13, FLAG_Z, true),
        (14, 0, true),
        (15, 0, false),
    ];
    for (cond, f, want) in cases {
        assert_eq!(condition_passed(f, cond), want, "cond {cond} flags {f:#x}");
    }
}

#[test]
fn mul_and_long_mul() {
    // MULS r2, r0, r1 ; UMULL r4(lo), r5(hi), r0, r1 ; SMULL r6, r7, r0, r1
    let (mut cpu, mut bus) = setup(&[0xE012_0190, 0xE085_4190, 0xE0C7_6190]);
    cpu.set_reg(0, 0xFFFF_FFFF);
    cpu.set_reg(1, 2);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(2), 0xFFFF_FFFE);
    assert_eq!(flags(&cpu), FLAG_N);
    run(&mut cpu, &mut bus, 2);
    assert_eq!((cpu.reg(5), cpu.reg(4)), (1, 0xFFFF_FFFE));
    assert_eq!((cpu.reg(7), cpu.reg(6)), (0xFFFF_FFFF, 0xFFFF_FFFE));
}
