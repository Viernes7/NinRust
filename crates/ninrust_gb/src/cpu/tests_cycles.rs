//! M-cycle count tables for all base and CB opcodes.

use super::test_bus::{setup, step_cycles};

/// Cycles with conditions NOT taken (illegal opcodes and 0xCB are 0).
#[rustfmt::skip]
const BASE: [u8; 256] = [
    1,3,2,2,1,1,2,1,5,2,2,2,1,1,2,1,
    2,3,2,2,1,1,2,1,3,2,2,2,1,1,2,1,
    2,3,2,2,1,1,2,1,2,2,2,2,1,1,2,1,
    2,3,2,2,3,3,3,1,2,2,2,2,1,1,2,1,
    1,1,1,1,1,1,2,1,1,1,1,1,1,1,2,1,
    1,1,1,1,1,1,2,1,1,1,1,1,1,1,2,1,
    1,1,1,1,1,1,2,1,1,1,1,1,1,1,2,1,
    2,2,2,2,2,2,1,2,1,1,1,1,1,1,2,1,
    1,1,1,1,1,1,2,1,1,1,1,1,1,1,2,1,
    1,1,1,1,1,1,2,1,1,1,1,1,1,1,2,1,
    1,1,1,1,1,1,2,1,1,1,1,1,1,1,2,1,
    1,1,1,1,1,1,2,1,1,1,1,1,1,1,2,1,
    2,3,3,4,3,4,2,4,2,4,3,0,3,6,2,4,
    2,3,3,0,3,4,2,4,2,4,3,0,3,0,2,4,
    3,3,2,0,0,4,2,4,4,1,4,0,0,0,2,4,
    3,3,2,1,0,4,2,4,3,2,4,1,0,0,2,4,
];

/// Extra cycles when the condition is taken (opcode, extra).
const TAKEN_EXTRA: [(u8, u64); 16] = [
    (0x20, 1),
    (0x28, 1),
    (0x30, 1),
    (0x38, 1),
    (0xC0, 3),
    (0xC8, 3),
    (0xD0, 3),
    (0xD8, 3),
    (0xC2, 1),
    (0xCA, 1),
    (0xD2, 1),
    (0xDA, 1),
    (0xC4, 3),
    (0xCC, 3),
    (0xD4, 3),
    (0xDC, 3),
];

const ILLEGAL: [u8; 11] = [
    0xD3, 0xDB, 0xDD, 0xE3, 0xE4, 0xEB, 0xEC, 0xED, 0xF4, 0xFC, 0xFD,
];

/// CB table: 2 cycles, 4 for (HL), 3 for BIT b,(HL).
const fn build_cb() -> [u8; 256] {
    let mut t = [2u8; 256];
    let mut i = 0;
    while i < 256 {
        if i & 7 == 6 {
            t[i] = if i >= 0x40 && i < 0x80 { 3 } else { 4 };
        }
        i += 1;
    }
    t
}
const CB: [u8; 256] = build_cb();

/// Flags making condition `cc` true (`taken`) or false.
fn flags_for(cc: u8, taken: bool) -> u8 {
    let set = match cc {
        0 | 2 => !taken,
        _ => taken,
    };
    if !set {
        0
    } else if cc < 2 {
        0x80
    } else {
        0x10
    }
}

#[test]
fn base_opcode_cycles() {
    for op in 0..=255u8 {
        if op == 0xCB || ILLEGAL.contains(&op) {
            continue;
        }
        let (mut cpu, mut bus) = setup(&[op, 0, 0]);
        cpu.regs.f = if let Some(&(_, _)) = TAKEN_EXTRA.iter().find(|e| e.0 == op) {
            flags_for((op >> 3) & 3, false)
        } else {
            0
        };
        assert_eq!(
            step_cycles(&mut cpu, &mut bus),
            u64::from(BASE[op as usize]),
            "op {op:#04x}"
        );
    }
}

#[test]
fn conditional_taken_cycles() {
    for &(op, extra) in &TAKEN_EXTRA {
        let (mut cpu, mut bus) = setup(&[op, 0, 0]);
        cpu.regs.f = flags_for((op >> 3) & 3, true);
        let expected = u64::from(BASE[op as usize]) + extra;
        assert_eq!(step_cycles(&mut cpu, &mut bus), expected, "op {op:#04x}");
    }
}

#[test]
fn cb_opcode_cycles() {
    for op in 0..=255u8 {
        let (mut cpu, mut bus) = setup(&[0xCB, op]);
        assert_eq!(
            step_cycles(&mut cpu, &mut bus),
            u64::from(CB[op as usize]),
            "cb {op:#04x}"
        );
    }
}
