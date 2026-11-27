//! Flag and unofficial-opcode tests.

use super::test_bus::{setup, step_cycles};
use super::{FLAG_C, FLAG_N, FLAG_V, FLAG_Z};

#[test]
fn adc_overflow_and_carry() {
    let (mut cpu, mut bus) = setup(&[0x69, 0x50, 0x69, 0x50, 0x69, 0xD0]);
    cpu.registers_mut().a = 0x50;
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().a, 0xA0);
    assert_eq!(
        cpu.registers().p & (FLAG_V | FLAG_N | FLAG_C),
        FLAG_V | FLAG_N
    );
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().a, 0xF0);
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().a, 0xC0);
    assert_eq!(cpu.registers().p & (FLAG_V | FLAG_C), FLAG_C);
}

#[test]
fn sbc_overflow_and_borrow() {
    let (mut cpu, mut bus) = setup(&[0xE9, 0xB0]);
    cpu.registers_mut().a = 0x50;
    cpu.registers_mut().p |= FLAG_C;
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().a, 0xA0);
    assert_eq!(cpu.registers().p & (FLAG_V | FLAG_C), FLAG_V);
}

#[test]
fn cmp_flags() {
    let (mut cpu, mut bus) = setup(&[0xC9, 0x40, 0xC9, 0x41, 0xC9, 0x3F]);
    cpu.registers_mut().a = 0x40;
    cpu.step(&mut bus);
    assert_eq!(
        cpu.registers().p & (FLAG_C | FLAG_Z | FLAG_N),
        FLAG_C | FLAG_Z
    );
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().p & (FLAG_C | FLAG_Z | FLAG_N), FLAG_N);
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().p & (FLAG_C | FLAG_Z | FLAG_N), FLAG_C);
}

#[test]
fn bit_flags() {
    let (mut cpu, mut bus) = setup(&[0x24, 0x10]);
    bus.mem[0x10] = 0xC0;
    cpu.registers_mut().a = 0x01;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 3);
    assert_eq!(
        cpu.registers().p & (FLAG_N | FLAG_V | FLAG_Z),
        FLAG_N | FLAG_V | FLAG_Z
    );
}

#[test]
fn lax_loads_a_and_x() {
    let (mut cpu, mut bus) = setup(&[0xA7, 0x10]);
    bus.mem[0x10] = 0x80;
    cpu.step(&mut bus);
    assert_eq!((cpu.registers().a, cpu.registers().x), (0x80, 0x80));
    assert_eq!(cpu.registers().p & FLAG_N, FLAG_N);
}

#[test]
fn sax_stores_a_and_x() {
    let (mut cpu, mut bus) = setup(&[0x87, 0x10]);
    cpu.registers_mut().a = 0xF0;
    cpu.registers_mut().x = 0x3C;
    cpu.step(&mut bus);
    assert_eq!(bus.mem[0x10], 0x30);
}

#[test]
fn dcp_decrements_then_compares() {
    let (mut cpu, mut bus) = setup(&[0xC7, 0x10]);
    bus.mem[0x10] = 0x41;
    cpu.registers_mut().a = 0x40;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 5);
    assert_eq!(bus.mem[0x10], 0x40);
    assert_eq!(cpu.registers().p & (FLAG_C | FLAG_Z), FLAG_C | FLAG_Z);
}

#[test]
fn isc_increments_then_subtracts() {
    let (mut cpu, mut bus) = setup(&[0xE7, 0x10]);
    bus.mem[0x10] = 0x0F;
    cpu.registers_mut().a = 0x20;
    cpu.registers_mut().p |= FLAG_C;
    cpu.step(&mut bus);
    assert_eq!(bus.mem[0x10], 0x10);
    assert_eq!(cpu.registers().a, 0x10);
}

#[test]
fn slo_rla_sre_rra() {
    let (mut cpu, mut bus) = setup(&[0x07, 0x10, 0x27, 0x10, 0x47, 0x10, 0x67, 0x10]);
    bus.mem[0x10] = 0x81;
    cpu.registers_mut().a = 0x01;
    cpu.step(&mut bus); // SLO: M=0x02, A=0x03, C=1
    assert_eq!((bus.mem[0x10], cpu.registers().a), (0x02, 0x03));
    assert_eq!(cpu.registers().p & FLAG_C, FLAG_C);
    cpu.step(&mut bus); // RLA: M=0x05, A=0x01
    assert_eq!((bus.mem[0x10], cpu.registers().a), (0x05, 0x01));
    cpu.step(&mut bus); // SRE: M=0x02, A=0x03, C=1
    assert_eq!((bus.mem[0x10], cpu.registers().a), (0x02, 0x03));
    cpu.step(&mut bus); // RRA: M=0x81 (C in), C=0, A=0x03+0x81
    assert_eq!((bus.mem[0x10], cpu.registers().a), (0x81, 0x84));
}

#[test]
fn anc_alr_arr_axs() {
    let (mut cpu, mut bus) = setup(&[0x0B, 0x80, 0x4B, 0xFF, 0x6B, 0xFF, 0xCB, 0x01]);
    cpu.registers_mut().a = 0xFF;
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().p & (FLAG_C | FLAG_N), FLAG_C | FLAG_N);
    cpu.registers_mut().a = 0x03;
    cpu.step(&mut bus); // ALR: (0x03 & 0xFF) >> 1
    assert_eq!(cpu.registers().a, 0x01);
    assert_eq!(cpu.registers().p & FLAG_C, FLAG_C);
    cpu.registers_mut().a = 0xFF;
    cpu.registers_mut().p |= FLAG_C;
    cpu.step(&mut bus); // ARR: 0xFF -> 0xFF, C=1, V=0
    assert_eq!(cpu.registers().a, 0xFF);
    assert_eq!(cpu.registers().p & (FLAG_C | FLAG_V), FLAG_C);
    cpu.registers_mut().x = 0x0F;
    cpu.step(&mut bus); // AXS: (0xFF & 0x0F) - 1 = 0x0E
    assert_eq!(cpu.registers().x, 0x0E);
    assert_eq!(cpu.registers().p & FLAG_C, FLAG_C);
}

#[test]
fn shy_page_cross_changes_target_high_byte() {
    // SHY $12F0,X with X=0x20: crosses into $1310; H+1 = 0x13.
    let (mut cpu, mut bus) = setup(&[0x9C, 0xF0, 0x12]);
    cpu.registers_mut().x = 0x20;
    cpu.registers_mut().y = 0xFF;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 5);
    assert_eq!(
        bus.log.last().map(|a| (a.addr, a.value, a.write)),
        Some((0x1310, 0x13, true))
    );
}

#[test]
fn shy_without_cross_stores_y_and_h_plus_one() {
    let (mut cpu, mut bus) = setup(&[0x9C, 0x00, 0x12]);
    cpu.registers_mut().x = 0x05;
    cpu.registers_mut().y = 0xFF;
    cpu.step(&mut bus);
    assert_eq!(bus.mem[0x1205], 0x13);
}

#[test]
fn las_tas_shx_sha() {
    let (mut cpu, mut bus) = setup(&[
        0xBB, 0x00, 0x10, 0x9B, 0x00, 0x10, 0x9E, 0x00, 0x10, 0x9F, 0x00, 0x10,
    ]);
    bus.mem[0x1001] = 0xF0;
    cpu.registers_mut().y = 1;
    cpu.registers_mut().sp = 0x3C;
    cpu.step(&mut bus);
    assert_eq!(
        (cpu.registers().a, cpu.registers().x, cpu.registers().sp),
        (0x30, 0x30, 0x30)
    );
    cpu.registers_mut().a = 0xFF;
    cpu.registers_mut().x = 0x7F;
    cpu.step(&mut bus); // TAS: SP = 0x7F, store 0x7F & 0x11
    assert_eq!(cpu.registers().sp, 0x7F);
    assert_eq!(bus.mem[0x1001], 0x11);
    cpu.step(&mut bus); // SHX
    assert_eq!(bus.mem[0x1001], 0x7F & 0x11);
    cpu.step(&mut bus); // SHA
    assert_eq!(bus.mem[0x1001], 0x7F & 0x11);
}

#[test]
fn ane_and_lxa() {
    let (mut cpu, mut bus) = setup(&[0x8B, 0xFF, 0xAB, 0x0F]);
    cpu.registers_mut().a = 0x01;
    cpu.registers_mut().x = 0x7E;
    cpu.step(&mut bus);
    assert_eq!(cpu.registers().a, 0x6E);
    cpu.step(&mut bus);
    // LXA uses the magic constant 0xFF: A = X = immediate.
    assert_eq!((cpu.registers().a, cpu.registers().x), (0x0F, 0x0F));
}

#[test]
fn multi_byte_nops_read_operands() {
    let (mut cpu, mut bus) = setup(&[0x1C, 0xFF, 0x12, 0x04, 0x20, 0x80, 0x00]);
    cpu.registers_mut().x = 1;
    assert_eq!(step_cycles(&mut cpu, &mut bus), 5);
    assert_eq!(step_cycles(&mut cpu, &mut bus), 3);
    assert_eq!(step_cycles(&mut cpu, &mut bus), 2);
}
