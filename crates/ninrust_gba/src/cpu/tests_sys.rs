use super::psr::{FLAG_I, FLAG_T};
use super::test_bus::{run, setup};
use super::{Cpu, Exception, Mode, StepResult};
use ninrust_core::state_format::{StateReader, StateWriter};

#[test]
fn bx_to_thumb() {
    let (mut cpu, mut bus) = setup(&[0xE12F_FF10]);
    cpu.set_reg(0, 0x101);
    run(&mut cpu, &mut bus, 1);
    assert!(cpu.in_thumb());
    assert_eq!(cpu.executing_pc(), 0x100);
}

#[test]
fn swi_hle_returns_comment_and_advances() {
    let (mut cpu, mut bus) = setup(&[0xEF12_3456]);
    assert_eq!(cpu.step(&mut bus), StepResult::Swi(0x12));
    assert_eq!(cpu.executing_pc(), 4);
    assert_eq!(cpu.mode(), Mode::Sys);
}

#[test]
fn swi_exception_when_not_hle() {
    let (mut cpu, mut bus) = setup(&[0xEF00_0000]);
    cpu.set_hle_swi(false);
    cpu.set_reg(13, 99);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.mode(), Mode::Svc);
    assert_eq!(cpu.reg(14), 4);
    assert_eq!(cpu.executing_pc(), 8);
    assert_eq!(cpu.spsr(), 0x1F);
    assert_ne!(cpu.cpsr() & FLAG_I, 0);
    assert_ne!(cpu.reg(13), 99, "banked sp");
}

#[test]
fn undefined_and_thumb_stub() {
    let (mut cpu, mut bus) = setup(&[0xE600_0010]);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.mode(), Mode::Und);
    assert_eq!((cpu.reg(14), cpu.executing_pc()), (4, 4));
}

#[test]
fn irq_entry() {
    let (mut cpu, mut bus) = setup(&[]);
    cpu.set_pc_arm(0x100);
    bus.irq = true;
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.mode(), Mode::Irq);
    assert_eq!(cpu.reg(14), 0x104);
    assert_eq!(cpu.spsr(), 0x1F);
    assert_eq!(cpu.executing_pc(), 0x18);
    assert_ne!(cpu.cpsr() & FLAG_I, 0);
    assert_eq!(cpu.cpsr() & FLAG_T, 0);
}

#[test]
fn irq_masked_by_i_flag() {
    let (mut cpu, mut bus) = setup(&[0xE1A0_0000]);
    cpu.set_cpsr(0x1F | FLAG_I);
    bus.irq = true;
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.mode(), Mode::Sys);
}

#[test]
fn msr_switches_banks() {
    // MSR cpsr_c,#0x11 ; MSR cpsr_c,#0x1F
    let (mut cpu, mut bus) = setup(&[0xE321_F011, 0xE321_F01F]);
    cpu.set_reg(8, 1);
    cpu.set_reg(13, 0x77);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.mode(), Mode::Fiq);
    assert_eq!((cpu.reg(8), cpu.reg(13)), (0, 0));
    cpu.set_reg(8, 2);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.mode(), Mode::Sys);
    assert_eq!((cpu.reg(8), cpu.reg(13)), (1, 0x77));
}

#[test]
fn msr_user_mode_only_flags_and_t_untouched() {
    // MSR cpsr_fc,#0xF0000013 style via register: MSR cpsr_fsxc, r0
    let (mut cpu, mut bus) = setup(&[0xE12F_F000]);
    cpu.set_cpsr(0x10);
    cpu.set_reg(0, 0xF000_0013 | FLAG_T);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.cpsr(), 0xF000_0010);
}

#[test]
fn movs_pc_lr_restores_cpsr() {
    let (mut cpu, mut bus) = setup(&[0xE1B0_F00E]); // MOVS pc, lr
    cpu.set_cpsr(0x13);
    cpu.set_spsr(0x6000_001F);
    cpu.set_reg(14, 0x200);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.cpsr(), 0x6000_001F);
    assert_eq!(cpu.executing_pc(), 0x200);
}

#[test]
fn branch_cost_is_2s_1n() {
    let (mut cpu, mut bus) = setup(&[0xE1A0_0000, 0xEA00_0010]);
    run(&mut cpu, &mut bus, 1);
    bus.reset_counters();
    run(&mut cpu, &mut bus, 2); // B, then the target instruction
    assert_eq!((bus.n, bus.s), (1, 3));
    assert_eq!(cpu.executing_pc(), 0x50);
}

#[test]
fn bl_sets_link() {
    let (mut cpu, mut bus) = setup(&[0xE1A0_0000, 0xEB00_0000]);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(cpu.reg(14), 8);
    assert_eq!(cpu.executing_pc(), 0xC);
}

#[test]
fn boot_state_and_save_load() {
    let mut cpu = Cpu::new();
    cpu.boot_to_rom(0x0800_0000);
    assert_eq!(
        (cpu.mode(), cpu.reg(13), cpu.cpsr()),
        (Mode::Sys, 0x0300_7F00, 0x1F)
    );
    cpu.enter_exception(Exception::Irq);
    assert_eq!(cpu.reg(13), 0x0300_7FA0);
    let mut w = StateWriter::new();
    cpu.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut other = Cpu::new();
    other.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(other.cpsr(), cpu.cpsr());
    assert_eq!(other.reg(13), cpu.reg(13));
    assert_eq!(other.executing_pc(), 0x18);
}
