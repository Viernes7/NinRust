use super::test_bus::run;
use super::test_bus::setup;

#[test]
fn ldr_misaligned_rotates() {
    let (mut cpu, mut bus) = setup(&[0xE591_0000]); // LDR r0,[r1]
    bus.put32(0x100, 0x4433_2211);
    cpu.set_reg(1, 0x101);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(0), 0x1144_3322);
}

#[test]
fn ldrh_ldrsh_misaligned() {
    // LDRH r0,[r1] ; LDRSH r2,[r1]
    let (mut cpu, mut bus) = setup(&[0xE1D1_00B0, 0xE1D1_20F0]);
    bus.put32(0x100, 0x0000_8000);
    cpu.set_reg(1, 0x101);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(cpu.reg(0), 0x0000_0080);
    assert_eq!(cpu.reg(2), 0xFFFF_FF80);
}

#[test]
fn ldrsb_and_strh() {
    // STRH r0,[r1] ; LDRSB r2,[r1]
    let (mut cpu, mut bus) = setup(&[0xE1C1_00B0, 0xE1D1_20D0]);
    cpu.set_reg(0, 0xABCD_80FF);
    cpu.set_reg(1, 0x200);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(bus.get32(0x200) & 0xFFFF, 0x80FF);
    assert_eq!(cpu.reg(2), 0xFFFF_FFFF);
}

#[test]
fn ldr_into_base_wins_over_writeback() {
    // LDR r1,[r1],#4
    let (mut cpu, mut bus) = setup(&[0xE491_1004]);
    bus.put32(0x100, 0x1234);
    cpu.set_reg(1, 0x100);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(1), 0x1234);
}

#[test]
fn str_pc_stores_plus_12() {
    // STR r15,[r1]
    let (mut cpu, mut bus) = setup(&[0xE581_F000]);
    cpu.set_reg(1, 0x100);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(bus.get32(0x100), 12);
}

#[test]
fn stm_empty_list_stores_pc_and_moves_base() {
    let (mut cpu, mut bus) = setup(&[0xE8A0_0000]); // STMIA r0!,{}
    cpu.set_reg(0, 0x100);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(bus.get32(0x100), 12);
    assert_eq!(cpu.reg(0), 0x140);
}

#[test]
fn ldm_empty_list_loads_pc() {
    let (mut cpu, mut bus) = setup(&[0xE8B0_0000]); // LDMIA r0!,{}
    bus.put32(0x100, 0x400);
    cpu.set_reg(0, 0x100);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(0), 0x140);
    assert_eq!(cpu.executing_pc(), 0x400);
}

#[test]
fn stm_base_in_list() {
    // STMIA r0!,{r0,r1} ; STMIA r1!,{r0,r1}
    let (mut cpu, mut bus) = setup(&[0xE8A0_0003, 0xE8A1_0003]);
    cpu.set_reg(0, 0x100);
    cpu.set_reg(1, 0x200);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(bus.get32(0x100), 0x100, "first in list stores old base");
    assert_eq!(cpu.reg(0), 0x108);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(bus.get32(0x204), 0x208, "later in list stores new base");
}

#[test]
fn ldm_base_in_list_no_writeback() {
    let (mut cpu, mut bus) = setup(&[0xE8B0_0003]); // LDMIA r0!,{r0,r1}
    bus.put32(0x100, 0xAAAA);
    bus.put32(0x104, 0xBBBB);
    cpu.set_reg(0, 0x100);
    run(&mut cpu, &mut bus, 1);
    assert_eq!((cpu.reg(0), cpu.reg(1)), (0xAAAA, 0xBBBB));
}

#[test]
fn ldm_stm_directions() {
    // STMDB r0!,{r1,r2} ; LDMIB r3,{r4,r5}
    let (mut cpu, mut bus) = setup(&[0xE920_0006, 0xE993_0030]);
    cpu.set_reg(0, 0x108);
    cpu.set_reg(1, 11);
    cpu.set_reg(2, 22);
    cpu.set_reg(3, 0x100);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(
        (bus.get32(0x100), bus.get32(0x104), cpu.reg(0)),
        (11, 22, 0x100)
    );
    run(&mut cpu, &mut bus, 1);
    assert_eq!((cpu.reg(4), cpu.reg(5)), (22, 0));
}

#[test]
fn swp_word_and_byte() {
    // SWP r2,r1,[r0] ; SWPB r3,r1,[r0]
    let (mut cpu, mut bus) = setup(&[0xE100_2091, 0xE140_3091]);
    bus.put32(0x100, 0x1122_3344);
    cpu.set_reg(0, 0x100);
    cpu.set_reg(1, 0xAABB_CCDD);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(cpu.reg(2), 0x1122_3344);
    assert_eq!(cpu.reg(3), 0xDD);
    assert_eq!(bus.get32(0x100), 0xAABB_CCDD);
}
