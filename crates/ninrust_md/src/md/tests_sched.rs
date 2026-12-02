//! Scheduler accounting: Z80 and PSG must receive exactly the MCLK of the frames run.

use super::*;
use crate::m68k::bus::M68kBus;
use ninrust_core::{InputState, System};

/// Z80 clock divider relative to MCLK.
const Z80_DIV: u64 = 15;
/// Z80 cycles per iteration of the counting loop (`inc hl` 6 + `jr` 12).
const LOOP_CYCLES: u64 = 18;

/// A 68000 loop mixing short and long instructions so that the line end
/// almost always falls in the middle of an instruction.
fn mixed_rom(region: u8) -> Vec<u8> {
    let mut rom = vec![0u8; 0x2_0000];
    rom[0..4].copy_from_slice(&0x00FF_FFF0u32.to_be_bytes());
    rom[4..8].copy_from_slice(&0x200u32.to_be_bytes());
    rom[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    rom[0x1F0] = region;
    let code: &[u8] = &[
        0x4E, 0x71, // nop
        0xC2, 0xC0, // mulu.w d0,d1 (38..70 cycles)
        0x4E, 0x71, // nop
        0x22, 0x3C, 0x12, 0x34, 0x56, 0x78, // move.l #imm,d1
        0x60, 0xF2, // bra.s loop
    ];
    rom[0x200..0x200 + code.len()].copy_from_slice(code);
    rom
}

/// Total Z80 cycles run, from the 16-bit HL counter of an `inc hl; jr -3` loop.
fn z80_cycles(md: &MegaDrive) -> u16 {
    u16::from(md.z80().regs().h) << 8 | u16::from(md.z80().regs().l)
}

struct Totals {
    z80: u64,
    psg: u64,
    lines: u64,
}

/// Runs `frames` frames and measures what the Z80 and the PSG received.
fn measure(region: u8, frames: u32) -> Totals {
    let mut md = MegaDrive::from_bytes(&mixed_rom(region)).unwrap();
    md.bus_mut().write16(0xA1_1200, 0x0100); // release the Z80 reset
    // Z80 program: loop: inc hl ; jr loop
    md.bus_mut().z80_ram[..3].copy_from_slice(&[0x23, 0x18, 0xFD]);
    let input = InputState::new();
    let mut hl_iterations = 0u64;
    let mut last = z80_cycles(&md);
    for _ in 0..frames {
        md.run_frame(&input);
        let now = z80_cycles(&md);
        hl_iterations += u64::from(now.wrapping_sub(last));
        last = now;
        let mut sink = Vec::new();
        md.drain_audio(&mut sink);
    }
    Totals {
        z80: hl_iterations * LOOP_CYCLES,
        psg: md.bus().psg.clocked_total(),
        lines: u64::from(frames) * u64::from(md.bus().vdp.lines_per_frame()),
    }
}

fn assert_exact(region: u8, label: &str) {
    let frames = 60;
    let t = measure(region, frames);
    let theory = t.lines * u64::from(LINE_MCLK) / Z80_DIV;
    let one_line = u64::from(LINE_MCLK) / Z80_DIV;
    eprintln!(
        "{label}: lines {} z80 {} psg {} theory {theory} (z80 {:+.3} %, psg {:+.3} %)",
        t.lines,
        t.z80,
        t.psg,
        (t.z80 as f64 / theory as f64 - 1.0) * 100.0,
        (t.psg as f64 / theory as f64 - 1.0) * 100.0
    );
    // The Z80 counter only has 18-cycle granularity; allow one line of slack.
    assert!(t.z80.abs_diff(theory) <= one_line, "{label}: Z80 off");
    assert!(t.psg.abs_diff(theory) <= one_line, "{label}: PSG off");
}

#[test]
fn z80_and_psg_cycles_match_theory_ntsc() {
    assert_exact(b'U', "NTSC");
}

#[test]
fn z80_and_psg_cycles_match_theory_pal() {
    assert_exact(b'E', "PAL");
}

#[test]
fn psg_gets_exactly_the_frame_clock_over_many_frames() {
    // Across whole frames the carry telescopes: the error never accumulates.
    let short = measure(b'U', 30);
    let long = measure(b'U', 120);
    let per_line = u64::from(LINE_MCLK) / Z80_DIV;
    let want = |t: &Totals| t.lines * per_line;
    assert!(short.psg.abs_diff(want(&short)) <= per_line);
    assert!(long.psg.abs_diff(want(&long)) <= per_line);
}

#[test]
fn line_carry_is_saved_with_the_state() {
    let mut a = MegaDrive::from_bytes(&mixed_rom(b'U')).unwrap();
    a.bus_mut().write16(0xA1_1200, 0x0100);
    a.bus_mut().z80_ram[..3].copy_from_slice(&[0x23, 0x18, 0xFD]);
    let input = InputState::new();
    for _ in 0..3 {
        a.run_frame(&input);
    }
    let mut b = MegaDrive::from_bytes(&mixed_rom(b'U')).unwrap();
    b.load_state(&a.save_state()).unwrap();
    for _ in 0..3 {
        a.run_frame(&input);
        b.run_frame(&input);
    }
    assert_eq!(a.save_state(), b.save_state());
}
