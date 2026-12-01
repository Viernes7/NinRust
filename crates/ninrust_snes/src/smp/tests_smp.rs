//! Unit tests of the SPC700 core on a flat 64 KiB bus.

use super::flags::*;
use super::{Regs, Smp, SmpBus};

struct Flat {
    ram: Vec<u8>,
    ops: Vec<char>,
}

impl SmpBus for Flat {
    fn read(&mut self, a: u16) -> u8 {
        self.ops.push('r');
        self.ram[a as usize]
    }
    fn write(&mut self, a: u16, v: u8) {
        self.ops.push('w');
        self.ram[a as usize] = v;
    }
    fn idle(&mut self) {
        self.ops.push('i');
    }
}

fn run(code: &[u8], regs: Regs, setup: impl Fn(&mut Vec<u8>)) -> (Smp, Flat, u32) {
    let mut bus = Flat {
        ram: vec![0; 0x10000],
        ops: vec![],
    };
    bus.ram[0x200..0x200 + code.len()].copy_from_slice(code);
    setup(&mut bus.ram);
    let mut smp = Smp::new();
    smp.set_regs(Regs { pc: 0x200, ..regs });
    let c = smp.step(&mut bus);
    (smp, bus, c)
}

fn r() -> Regs {
    Regs::default()
}

#[test]
fn adc_flags() {
    let (s, _, c) = run(&[0x88, 0x01], Regs { a: 0x7F, ..r() }, |_| {});
    assert_eq!(c, 2);
    assert_eq!(s.regs().a, 0x80);
    assert_eq!(s.regs().psw & (N | V | H | C | Z), N | V | H);
    let (s, ..) = run(&[0x88, 0x01], Regs { a: 0xFF, ..r() }, |_| {});
    assert_eq!(s.regs().psw & (C | Z | H), C | Z | H);
}

#[test]
fn sbc_and_cmp_flags() {
    let (s, ..) = run(
        &[0xA8, 0x01],
        Regs {
            a: 0x00,
            psw: C,
            ..r()
        },
        |_| {},
    );
    assert_eq!(s.regs().a, 0xFF);
    assert_eq!(s.regs().psw & (N | C), N);
    let (s, _, _) = run(&[0x68, 0x10], Regs { a: 0x10, ..r() }, |_| {});
    assert_eq!(s.regs().psw & (Z | C | N), Z | C);
}

#[test]
fn div_normal_and_overflow() {
    let (s, _, c) = run(
        &[0x9E],
        Regs {
            a: 100,
            y: 0,
            x: 7,
            ..r()
        },
        |_| {},
    );
    assert_eq!(c, 12);
    assert_eq!((s.regs().a, s.regs().y), (14, 2));
    assert_eq!(s.regs().psw & V, 0);
    let (s, ..) = run(
        &[0x9E],
        Regs {
            a: 0,
            y: 0xFF,
            x: 1,
            ..r()
        },
        |_| {},
    );
    assert_ne!(s.regs().psw & V, 0);
    assert_eq!(
        (s.regs().a as u32, s.regs().y as u32),
        (
            255u32 - (0xFF00u32 - 512) / 255,
            1 + (0xFF00u32 - 512) % 255
        )
    );
}

#[test]
fn daa_das() {
    let (s, ..) = run(&[0xDF], Regs { a: 0x9A, ..r() }, |_| {});
    assert_eq!(s.regs().a, 0x00);
    assert_ne!(s.regs().psw & C, 0);
    let (s, ..) = run(
        &[0xBE],
        Regs {
            a: 0x00,
            psw: C | H,
            ..r()
        },
        |_| {},
    );
    assert_eq!(s.regs().a, 0x00);
}

#[test]
fn tcall_uses_vector() {
    let (s, _, c) = run(&[0x31], Regs { sp: 0xEF, ..r() }, |ram| {
        ram[0xFFDE - 6] = 0x34;
        ram[0xFFDE - 5] = 0x12;
    });
    assert_eq!(c, 8);
    assert_eq!(s.regs().pc, 0x1234);
    assert_eq!(s.regs().sp, 0xED);
}

#[test]
fn movw_and_direct_page_select() {
    let (s, ..) = run(&[0xBA, 0x10], Regs { psw: P, ..r() }, |ram| {
        ram[0x110] = 0x34;
        ram[0x111] = 0x92;
        ram[0x10] = 0xFF;
    });
    assert_eq!((s.regs().a, s.regs().y), (0x34, 0x92));
    assert_ne!(s.regs().psw & N, 0);
}

#[test]
fn sleep_halts() {
    let (mut s, mut bus, c) = run(&[0xEF], r(), |_| {});
    assert_eq!(c, 7);
    assert!(s.halted());
    assert_eq!(s.step(&mut bus), 1);
}

#[test]
fn every_opcode_takes_at_least_two_cycles() {
    for op in 0..=255u8 {
        let regs = Regs { sp: 0xEF, ..r() };
        let (_, bus, c) = run(&[op, 0x10, 0x00], regs, |_| {});
        assert!(c >= 2, "opcode {op:02X} took {c}");
        assert_eq!(c as usize, bus.ops.len(), "opcode {op:02X}");
    }
}
