//! Instruction-level unit tests.

use super::Z80;
use super::flags::*;
use super::test_bus::TestBus;

fn setup(code: &[u8]) -> (Z80, TestBus) {
    let mut bus = TestBus::new();
    bus.load(0, code);
    let mut cpu = Z80::new();
    cpu.reset();
    (cpu, bus)
}

fn daa_ref(a: u8, f: u8) -> (u8, u8) {
    super::alu::daa(a, f)
}

#[test]
fn daa_after_add_all_cases() {
    // 0x15 + 0x27 = 0x3C -> 0x42
    let (mut cpu, mut bus) = setup(&[0x3E, 0x15, 0xC6, 0x27, 0x27]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert_eq!(cpu.regs().a, 0x42);
    assert_eq!(cpu.regs().f & C, 0);
    // 0x99 + 0x01 -> 0x9A -> 0x00 with carry
    let (mut cpu, mut bus) = setup(&[0x3E, 0x99, 0xC6, 0x01, 0x27]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert_eq!(cpu.regs().a, 0x00);
    assert_ne!(cpu.regs().f & C, 0);
    assert_ne!(cpu.regs().f & Z, 0);
    // half carry: 0x08 + 0x08 = 0x10 (H) -> 0x16
    let (mut cpu, mut bus) = setup(&[0x3E, 0x08, 0xC6, 0x08, 0x27]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert_eq!(cpu.regs().a, 0x16);
}

#[test]
fn daa_after_sub_all_cases() {
    // 0x42 - 0x15 = 0x2D (H) -> 0x27
    let (mut cpu, mut bus) = setup(&[0x3E, 0x42, 0xD6, 0x15, 0x27]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert_eq!(cpu.regs().a, 0x27);
    assert_ne!(cpu.regs().f & N, 0);
    // 0x10 - 0x20 = 0xF0 with carry -> 0x90 with carry
    let (mut cpu, mut bus) = setup(&[0x3E, 0x10, 0xD6, 0x20, 0x27]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert_eq!(cpu.regs().a, 0x90);
    assert_ne!(cpu.regs().f & C, 0);
    // direct table checks of the H flag after DAA
    assert_eq!(daa_ref(0x0A, 0).1 & H, H);
    assert_eq!(daa_ref(0x0A, N).1 & H, 0);
    assert_eq!(daa_ref(0x05, N | H).1 & H, H);
    assert_eq!(daa_ref(0x16, N | H).1 & H, 0);
    assert_eq!(daa_ref(0x00, N | H | C).0, 0x9A);
}

#[test]
fn bit_hl_takes_xy_from_wz() {
    // LD HL,0x4000 ; BIT 0,(HL) with WZ preset
    let (mut cpu, mut bus) = setup(&[0x21, 0x00, 0x40, 0xCB, 0x46]);
    cpu.step(&mut bus);
    cpu.regs_mut().wz = 0x2800;
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().f & XY, XY);
    assert_ne!(cpu.regs().f & Z, 0);
    cpu.regs_mut().pc = 3;
    cpu.regs_mut().wz = 0x0000;
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().f & XY, 0);
}

#[test]
fn bit_register_takes_xy_from_operand() {
    let (mut cpu, mut bus) = setup(&[0x06, 0x28, 0xCB, 0x40]);
    cpu.step(&mut bus);
    let t = cpu.step(&mut bus);
    assert_eq!(t, 8);
    assert_eq!(cpu.regs().f & XY, XY);
}

#[test]
fn ldir_copies_and_sets_flags() {
    let (mut cpu, mut bus) = setup(&[
        0x21, 0x00, 0x10, 0x11, 0x00, 0x20, 0x01, 0x03, 0x00, 0xED, 0xB0,
    ]);
    bus.load(0x1000, &[1, 2, 3]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert_eq!(cpu.step(&mut bus), 21);
    assert_eq!(cpu.step(&mut bus), 21);
    assert_eq!(cpu.step(&mut bus), 16);
    assert_eq!(&bus.mem[0x2000..0x2003], &[1, 2, 3]);
    assert_eq!(cpu.regs().bc(), 0);
    assert_eq!(cpu.regs().f & (P | H | N), 0);
    assert_eq!(cpu.pc(), 11);
}

#[test]
fn cpir_stops_on_match() {
    let (mut cpu, mut bus) = setup(&[0x21, 0x00, 0x10, 0x01, 0x05, 0x00, 0x3E, 0x03, 0xED, 0xB1]);
    bus.load(0x1000, &[9, 8, 3, 7, 7]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    let mut total = 0;
    while cpu.pc() < 10 {
        total += cpu.step(&mut bus);
    }
    assert_eq!(total, 21 + 21 + 16);
    assert_eq!(cpu.regs().hl(), 0x1003);
    assert_eq!(cpu.regs().bc(), 2);
    assert_ne!(cpu.regs().f & Z, 0);
    assert_ne!(cpu.regs().f & P, 0);
}

#[test]
fn r_counts_prefixes() {
    // NOP, DD 21 nn nn (LD IX,nn), CB 00 (RLC B), DD CB 00 06 (RLC (IX+0)), ED 44
    let (mut cpu, mut bus) = setup(&[
        0x00, 0xDD, 0x21, 0x00, 0x00, 0xCB, 0x00, 0xDD, 0xCB, 0x00, 0x06, 0xED, 0x44,
    ]);
    let mut seen = Vec::new();
    for _ in 0..5 {
        cpu.step(&mut bus);
        seen.push(cpu.regs().r);
    }
    assert_eq!(seen, vec![1, 3, 5, 7, 9]);
}

#[test]
fn r_keeps_bit_7() {
    let (mut cpu, mut bus) = setup(&[0x00]);
    cpu.regs_mut().r = 0xFF;
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().r, 0x80);
}

#[test]
fn indexed_undocumented_registers() {
    // LD IX,0x1234 ; LD A,IXH ; LD IXL,0x99 ; ADD A,IXL
    let (mut cpu, mut bus) = setup(&[
        0xDD, 0x21, 0x34, 0x12, 0xDD, 0x7C, 0xDD, 0x2E, 0x99, 0xDD, 0x85,
    ]);
    assert_eq!(cpu.step(&mut bus), 14);
    assert_eq!(cpu.step(&mut bus), 8);
    assert_eq!(cpu.regs().a, 0x12);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().ix, 0x1299);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().a, 0x12u8.wrapping_add(0x99));
}

#[test]
fn ddcb_copies_result_to_register() {
    // LD IX,0x3000 ; DDCB 02 00 (RLC (IX+2),B)
    let (mut cpu, mut bus) = setup(&[0xDD, 0x21, 0x00, 0x30, 0xDD, 0xCB, 0x02, 0x00]);
    bus.mem[0x3002] = 0x81;
    cpu.step(&mut bus);
    assert_eq!(cpu.step(&mut bus), 23);
    assert_eq!(bus.mem[0x3002], 0x03);
    assert_eq!(cpu.regs().b, 0x03);
    assert_eq!(cpu.regs().f & C, C);
}

#[test]
fn sll_sets_bit_zero() {
    let (mut cpu, mut bus) = setup(&[0x06, 0x80, 0xCB, 0x30]);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().b, 0x01);
    assert_eq!(cpu.regs().f & C, C);
}

#[test]
fn timings_of_common_instructions() {
    let cases: &[(&[u8], u32)] = &[
        (&[0x00], 4),
        (&[0x01, 1, 2], 10),
        (&[0x34], 11),
        (&[0x09], 11),
        (&[0xCD, 0x10, 0x00], 17),
        (&[0x20, 0x05], 12),
        (&[0xC9], 10),
        (&[0xE3], 19),
        (&[0xFD, 0x34, 0x01], 23),
        (&[0xDD, 0x36, 0x01, 0x55], 19),
        (&[0xED, 0x4A], 15),
        (&[0xED, 0x73, 0x00, 0x40], 20),
        (&[0x3A, 0x00, 0x40], 13),
        (&[0x10, 0x00], 8),
    ];
    for (code, expect) in cases {
        let (mut cpu, mut bus) = setup(code);
        cpu.regs_mut().f = 0;
        cpu.regs_mut().b = 1;
        assert_eq!(cpu.step(&mut bus), *expect, "{code:02X?}");
    }
}

#[test]
fn in_out_use_full_address() {
    let (mut cpu, mut bus) = setup(&[0x3E, 0x12, 0xD3, 0x34, 0xDB, 0x56]);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(bus.port_writes, vec![(0x1234, 0x12)]);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().a, 0xFF);
}

#[test]
fn scf_uses_q_register() {
    // XOR A (writes F) ; SCF -> XY from A|F^q = 0
    let (mut cpu, mut bus) = setup(&[0x3E, 0x28, 0xB7, 0x37]);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs().f & XY, XY);
    assert_eq!(cpu.regs().f & C, C);
}
