//! ALU, DAA and CB behaviour tests.

use super::registers::{FLAG_C, FLAG_H, FLAG_N, FLAG_Z};
use super::test_bus::{setup, step_cycles};

/// Runs `prog` with A and F preset; returns (A, F).
fn run_a(prog: &[u8], a: u8, f: u8) -> (u8, u8) {
    let (mut cpu, mut bus) = setup(prog);
    cpu.regs.a = a;
    cpu.regs.f = f;
    step_cycles(&mut cpu, &mut bus);
    (cpu.regs.a, cpu.regs.f)
}

#[test]
fn add_adc_flags() {
    assert_eq!(run_a(&[0xC6, 0x01], 0x0F, 0), (0x10, FLAG_H));
    assert_eq!(
        run_a(&[0xC6, 0x01], 0xFF, 0),
        (0x00, FLAG_Z | FLAG_H | FLAG_C)
    );
    assert_eq!(
        run_a(&[0xCE, 0x00], 0xFF, FLAG_C),
        (0x00, FLAG_Z | FLAG_H | FLAG_C)
    );
    assert_eq!(run_a(&[0xCE, 0x0E], 0x01, FLAG_C), (0x10, FLAG_H));
}

#[test]
fn sub_sbc_cp_flags() {
    assert_eq!(
        run_a(&[0xD6, 0x01], 0x00, 0),
        (0xFF, FLAG_N | FLAG_H | FLAG_C)
    );
    assert_eq!(run_a(&[0xD6, 0x01], 0x10, 0), (0x0F, FLAG_N | FLAG_H));
    assert_eq!(
        run_a(&[0xDE, 0x00], 0x00, FLAG_C),
        (0xFF, FLAG_N | FLAG_H | FLAG_C)
    );
    assert_eq!(
        run_a(&[0xDE, 0x0F], 0x10, FLAG_C),
        (0x00, FLAG_Z | FLAG_N | FLAG_H)
    );
    assert_eq!(run_a(&[0xFE, 0x20], 0x10, 0), (0x10, FLAG_N | FLAG_C));
    assert_eq!(run_a(&[0xFE, 0x10], 0x10, 0), (0x10, FLAG_Z | FLAG_N));
}

#[test]
fn logic_flags() {
    assert_eq!(run_a(&[0xE6, 0x0F], 0xF0, FLAG_C), (0x00, FLAG_Z | FLAG_H));
    assert_eq!(run_a(&[0xAF], 0x55, 0xF0), (0x00, FLAG_Z));
    assert_eq!(run_a(&[0xF6, 0x01], 0x00, 0xF0), (0x01, 0));
}

#[test]
fn inc_dec_keep_carry() {
    assert_eq!(run_a(&[0x3C], 0x0F, FLAG_C), (0x10, FLAG_H | FLAG_C));
    assert_eq!(run_a(&[0x3C], 0xFF, 0), (0x00, FLAG_Z | FLAG_H));
    assert_eq!(
        run_a(&[0x3D], 0x10, FLAG_C),
        (0x0F, FLAG_N | FLAG_H | FLAG_C)
    );
    assert_eq!(run_a(&[0x3D], 0x01, 0), (0x00, FLAG_Z | FLAG_N));
}

#[test]
fn add_hl_carries() {
    let (mut cpu, mut bus) = setup(&[0x09]);
    cpu.regs.set_hl(0x0FFF);
    cpu.regs.set_bc(0x0001);
    cpu.regs.f = FLAG_Z;
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.hl(), cpu.regs.f), (0x1000, FLAG_Z | FLAG_H));
    let (mut cpu, mut bus) = setup(&[0x09]);
    cpu.regs.set_hl(0xFFFF);
    cpu.regs.set_bc(0x0001);
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.hl(), cpu.regs.f), (0x0000, FLAG_H | FLAG_C));
}

#[test]
fn add_sp_negative_one() {
    let (mut cpu, mut bus) = setup(&[0xE8, 0xFF]);
    cpu.regs.sp = 0x0001;
    cpu.regs.f = 0xF0;
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.sp, cpu.regs.f), (0x0000, FLAG_H | FLAG_C));
    let (mut cpu, mut bus) = setup(&[0xF8, 0xFF]);
    cpu.regs.sp = 0x1000;
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.hl(), cpu.regs.f), (0x0FFF, 0));
}

/// Independent DAA reference: returns (A, F).
fn ref_daa(a: u8, n: bool, h: bool, c: bool) -> (u8, u8) {
    let mut r = i32::from(a);
    let mut carry = c;
    if !n {
        if c || r > 0x99 {
            r += 0x60;
            carry = true;
        }
        if h || (r & 0xF) > 9 {
            r += 6;
        }
    } else {
        if c {
            r -= 0x60;
        }
        if h {
            r -= 6;
        }
    }
    let r = (r & 0xFF) as u8;
    let f = (if r == 0 { FLAG_Z } else { 0 })
        | (if n { FLAG_N } else { 0 })
        | (if carry { FLAG_C } else { 0 });
    (r, f)
}

#[test]
fn daa_matches_reference() {
    for a in 0..=255u8 {
        for fl in 0..8u8 {
            let (n, h, c) = (fl & 1 != 0, fl & 2 != 0, fl & 4 != 0);
            let f = (if n { FLAG_N } else { 0 })
                | (if h { FLAG_H } else { 0 })
                | (if c { FLAG_C } else { 0 });
            assert_eq!(
                run_a(&[0x27], a, f),
                ref_daa(a, n, h, c),
                "a={a:#04x} n={n} h={h} c={c}"
            );
        }
    }
}

#[test]
fn cb_rotates_through_carry() {
    let (mut cpu, mut bus) = setup(&[0xCB, 0x10, 0xCB, 0x18]);
    cpu.regs.b = 0x80;
    cpu.regs.f = FLAG_C;
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.b, cpu.regs.f), (0x01, FLAG_C));
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.b, cpu.regs.f), (0x80, FLAG_C));
}

#[test]
fn cb_swap_sra_srl_sla() {
    let (mut cpu, mut bus) = setup(&[0xCB, 0x37, 0xCB, 0x2F, 0xCB, 0x3F, 0xCB, 0x27]);
    cpu.regs.a = 0xF1;
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.a, cpu.regs.f), (0x1F, 0));
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.a, cpu.regs.f), (0x0F, FLAG_C));
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.a, cpu.regs.f), (0x07, FLAG_C));
    cpu.regs.a = 0x80;
    step_cycles(&mut cpu, &mut bus);
    assert_eq!((cpu.regs.a, cpu.regs.f), (0x00, FLAG_Z | FLAG_C));
}

#[test]
fn rotate_a_clears_zero() {
    assert_eq!(run_a(&[0x07], 0x00, FLAG_Z), (0x00, 0));
    assert_eq!(run_a(&[0x17], 0x80, 0), (0x00, FLAG_C));
}

#[test]
fn bit_res_set() {
    let (mut cpu, mut bus) = setup(&[0xCB, 0x7C, 0xCB, 0x46, 0xCB, 0xC6, 0xCB, 0x86]);
    cpu.regs.f = FLAG_C;
    cpu.regs.h = 0x00;
    step_cycles(&mut cpu, &mut bus);
    assert_eq!(cpu.regs.f, FLAG_Z | FLAG_H | FLAG_C);
    cpu.regs.h = 0xC8;
    bus.mem[0xC800] = 0x00;
    step_cycles(&mut cpu, &mut bus);
    assert_eq!(cpu.regs.f, FLAG_Z | FLAG_H | FLAG_C);
    step_cycles(&mut cpu, &mut bus);
    assert_eq!(bus.mem[0xC800], 0x01);
    step_cycles(&mut cpu, &mut bus);
    assert_eq!(bus.mem[0xC800], 0x00);
}
