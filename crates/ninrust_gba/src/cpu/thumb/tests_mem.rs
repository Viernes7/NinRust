use super::super::test_bus::run;
use super::tests_alu::tsetup;

#[test]
fn pc_relative_load_aligns() {
    // NOP ; LDR r0,[pc,#4]  (pc=2+4=6 -> 4 + 4 = 8)
    let (mut cpu, mut bus) = tsetup(&[0x46C0, 0x4801]);
    bus.put32(8, 0xCAFE_F00D);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(cpu.reg(0), 0xCAFE_F00D);
}

#[test]
fn ldr_str_reg_misaligned() {
    // STR r0,[r1,r2] ; LDR r3,[r1,r2]
    let (mut cpu, mut bus) = tsetup(&[0x5088, 0x588B]);
    cpu.set_reg(0, 0x4433_2211);
    cpu.set_reg(1, 0x100);
    cpu.set_reg(2, 1);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(bus.get32(0x100), 0x4433_2211);
    assert_eq!(cpu.reg(3), 0x1144_3322);
}

#[test]
fn halfword_and_signed_loads() {
    // STRH r0,[r1,r2] ; LDSB r3,[r1,r2] ; LDRH r4,[r1,r2] ; LDSH r5,[r1,r2]
    let (mut cpu, mut bus) = tsetup(&[0x5288, 0x568B, 0x5A8C, 0x5E8D]);
    cpu.set_reg(0, 0x8080);
    cpu.set_reg(1, 0x200);
    run(&mut cpu, &mut bus, 4);
    assert_eq!(cpu.reg(3), 0xFFFF_FF80);
    assert_eq!(cpu.reg(4), 0x8080);
    assert_eq!(cpu.reg(5), 0xFFFF_8080);
    cpu.set_reg(2, 1);
    cpu.set_pc_thumb(6);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(5), 0xFFFF_FF80);
}

#[test]
fn imm_offset_byte_and_word() {
    // STR r0,[r1,#8] ; STRB r0,[r1,#3] ; LDRB r2,[r1,#3] ; LDRH r3,[r1,#2] ; STRH r0,[r1,#4]
    let (mut cpu, mut bus) = tsetup(&[0x6088, 0x70C8, 0x78CA, 0x884B, 0x8088]);
    cpu.set_reg(0, 0xAABB_CCDD);
    cpu.set_reg(1, 0x300);
    run(&mut cpu, &mut bus, 5);
    assert_eq!(bus.get32(0x308), 0xAABB_CCDD);
    assert_eq!(cpu.reg(2), 0xDD);
    assert_eq!(bus.get32(0x304) & 0xFFFF, 0xCCDD);
}

#[test]
fn sp_relative_and_addresses() {
    // STR r0,[sp,#4] ; LDR r1,[sp,#4] ; ADD r2,sp,#8 ; ADD r3,pc,#4 ; ADD sp,#-8
    let (mut cpu, mut bus) = tsetup(&[0x9001, 0x9901, 0xAA02, 0xA301, 0xB082]);
    cpu.set_reg(0, 77);
    cpu.set_reg(13, 0x400);
    run(&mut cpu, &mut bus, 5);
    assert_eq!(cpu.reg(1), 77);
    assert_eq!(cpu.reg(2), 0x408);
    assert_eq!(cpu.reg(3), (10 & !2) + 4);
    assert_eq!(cpu.reg(13), 0x3F8);
}

#[test]
fn push_pop_with_lr_and_pc() {
    // PUSH {r0,r1,lr} ; POP {r2,r3,pc}
    let (mut cpu, mut bus) = tsetup(&[0xB503, 0xBD0C]);
    cpu.set_reg(0, 1);
    cpu.set_reg(1, 2);
    cpu.set_reg(14, 0x1235);
    cpu.set_reg(13, 0x400);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(13), 0x3F4);
    assert_eq!(bus.get32(0x3F4), 1);
    assert_eq!(bus.get32(0x3FC), 0x1235);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(2), 1);
    assert_eq!(cpu.reg(3), 2);
    assert_eq!(cpu.reg(13), 0x400);
    assert!(cpu.in_thumb());
    assert_eq!(cpu.pc(), 0x1234);
}

#[test]
fn empty_rlist_quirks() {
    // PUSH {} ; STMIA r0!,{}
    let (mut cpu, mut bus) = tsetup(&[0xB400, 0xC000]);
    cpu.set_reg(13, 0x400);
    cpu.set_reg(0, 0x500);
    run(&mut cpu, &mut bus, 2);
    assert_eq!(cpu.reg(13), 0x3C0);
    assert_eq!(cpu.reg(0), 0x540);
}

#[test]
fn ldmia_stmia_base_rules() {
    // STMIA r0!,{r0,r1} ; STMIA r1!,{r0,r1} ; LDMIA r2!,{r2,r3}
    let (mut cpu, mut bus) = tsetup(&[0xC003, 0xC103, 0xCA0C]);
    cpu.set_reg(0, 0x100);
    cpu.set_reg(1, 0x200);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(bus.get32(0x100), 0x100);
    assert_eq!(cpu.reg(0), 0x108);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(bus.get32(0x204), 0x208);
    bus.put32(0x300, 0xAAAA);
    cpu.set_reg(2, 0x300);
    run(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.reg(2), 0xAAAA);
}

#[test]
fn ldr_cycle_counts() {
    let (mut cpu, mut bus) = tsetup(&[0x6808]); // LDR r0,[r1]
    cpu.set_reg(1, 0x100);
    run(&mut cpu, &mut bus, 1);
    bus.reset_counters();
    cpu.set_pc_thumb(0);
    run(&mut cpu, &mut bus, 1);
    // refill (N+S) + next fetch (S) + data (N) + 1I
    assert_eq!((bus.n, bus.s, bus.i), (2, 2, 1));
}
