//! Tests for the DS-collection Line-A compatibility mode.

use super::compat::needs_line_branch;
use super::*;
use ninrust_core::InputState;
use ninrust_core::System;

/// `btst #0,($A11100).l` followed by `op`.
fn poll(op: u16) -> Vec<u8> {
    let mut v = vec![0x08, 0x39, 0x00, 0x00, 0x00, 0xA1, 0x11, 0x00];
    v.extend_from_slice(&op.to_be_bytes());
    v
}

fn rom(code: &[u8]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x2_0000];
    rom[0..4].copy_from_slice(&0x00FF_FFF0u32.to_be_bytes());
    rom[4..8].copy_from_slice(&0x200u32.to_be_bytes());
    for vec in 2..64 {
        rom[vec * 4..vec * 4 + 4].copy_from_slice(&0x400u32.to_be_bytes());
    }
    rom[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    rom[0x190..0x193].copy_from_slice(b"J6 ");
    rom[0x1F0] = b'U';
    rom[0x200..0x200 + code.len()].copy_from_slice(code);
    // ErrorTrap at 0x400: sets d7 = 0xBAD and loops.
    rom[0x400..0x408].copy_from_slice(&[0x3E, 0x3C, 0x0B, 0xAD, 0x60, 0xFE, 0x4E, 0x71]);
    rom
}

#[test]
fn detects_line_op_after_busack_poll() {
    assert!(needs_line_branch(&rom(&poll(0xA6F6))));
    assert!(needs_line_branch(&rom(&poll(0xF6F6))));
    assert!(!needs_line_branch(&rom(&poll(0x66F6))));
    assert!(!needs_line_branch(&rom(&[0xA6, 0xF6])));
    assert!(!needs_line_branch(&[0xA6; 4]));
}

#[test]
fn sonic_classic_collection_wait_loop_runs() {
    // Release the Z80 reset, request the bus, then the btst/A6F6 wait loop and `move.w #1,d6`.
    let mut code = vec![0x33, 0xFC, 0x01, 0x00, 0x00, 0xA1, 0x12, 0x00];
    code.extend_from_slice(&[0x33, 0xFC, 0x01, 0x00, 0x00, 0xA1, 0x11, 0x00]);
    code.extend(poll(0xA6F6));
    code.extend_from_slice(&[0x3C, 0x3C, 0x00, 0x01, 0x60, 0xFE]);
    let mut md = MegaDrive::from_bytes(&rom(&code)).unwrap();
    md.run_frame(&InputState::new());
    assert_eq!(md.m68k().d(6) & 0xFFFF, 1);
    assert_eq!(md.m68k().d(7), 0, "no exception may be taken");
    // The same code on an unpatched CPU trips the Line-A vector.
    let mut plain = MegaDrive::from_bytes(&rom(&code)).unwrap();
    plain.m68k.set_line_ops_as_branch(false);
    plain.run_frame(&InputState::new());
    assert_eq!(plain.m68k().d(7) & 0xFFFF, 0x0BAD);
    // Reset and save states keep the compatibility mode.
    md.reset();
    assert!(md.m68k().line_ops_as_branch());
    let state = md.save_state();
    md.load_state(&state).unwrap();
    assert!(md.m68k().line_ops_as_branch());
}
