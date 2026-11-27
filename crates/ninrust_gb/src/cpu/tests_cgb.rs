//! CGB-specific CPU behaviour: post-boot registers and STOP.

use super::Cpu;
use super::test_bus::{setup, step_cycles};
use crate::model::Model;

#[test]
fn cgb_post_boot_registers() {
    let cpu = Cpu::for_model(Model::Cgb);
    assert_eq!(cpu.regs.a, 0x11);
    assert_eq!(cpu.regs.af(), 0x1180);
    assert_eq!((cpu.regs.b, cpu.regs.c), (0x00, 0x00));
    assert_eq!((cpu.regs.d, cpu.regs.e), (0xFF, 0x56));
    assert_eq!((cpu.regs.h, cpu.regs.l), (0x00, 0x0D));
    assert_eq!((cpu.regs.sp, cpu.regs.pc), (0xFFFE, 0x0100));
}

#[test]
fn dmg_model_matches_new() {
    assert_eq!(Cpu::for_model(Model::Dmg).regs, Cpu::new().regs);
}

#[test]
fn stop_with_speed_switch_takes_two_cycles_and_calls_once() {
    let (mut cpu, mut bus) = setup(&[0x10, 0x00]);
    bus.switch_result = true;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 2);
    assert_eq!(bus.switch_calls, 1);
}

#[test]
fn stop_without_switch_is_two_cycle_nop() {
    let (mut cpu, mut bus) = setup(&[0x10, 0x00]);
    assert_eq!(step_cycles(&mut cpu, &mut bus), 2);
    assert_eq!(bus.switch_calls, 1);
}
