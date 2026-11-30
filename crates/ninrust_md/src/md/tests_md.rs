use super::*;
use ninrust_core::{InputState, System};

/// Builds a ROM: header, vectors and `code` at 0x200.
fn rom_with(code: &[u8], region: u8) -> Vec<u8> {
    let mut rom = vec![0u8; 0x2_0000];
    rom[0..4].copy_from_slice(&0x00FF_FFF0u32.to_be_bytes());
    rom[4..8].copy_from_slice(&0x200u32.to_be_bytes());
    rom[0x78..0x7C].copy_from_slice(&0x300u32.to_be_bytes()); // level 6 autovector
    rom[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    rom[0x190..0x193].copy_from_slice(b"J6 ");
    rom[0x1F0] = region;
    rom[0x200..0x200 + code.len()].copy_from_slice(code);
    rom
}

/// Enables display + V-int, then writes VRAM words in a loop.
const VRAM_LOOP: &[u8] = &[
    0x33, 0xFC, 0x81, 0x64, 0x00, 0xC0, 0x00, 0x04, // move.w #$8164,$C00004 (display+vint)
    0x23, 0xFC, 0x40, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x04, // move.l #$40000000,$C00004
    0x46, 0xFC, 0x20, 0x00, // move #$2000,sr (unmask)
    0x33, 0xFC, 0x12, 0x34, 0x00, 0xC0, 0x00, 0x00, // move.w #$1234,$C00000
    0x60, 0xF6, // bra.s loop
];

fn rom_vdp() -> Vec<u8> {
    let mut rom = rom_with(VRAM_LOOP, b'U');
    // level 6 handler at 0x300: addq.l #1,$FF0000 ; rte
    rom[0x300..0x308].copy_from_slice(&[0x52, 0xB9, 0x00, 0xFF, 0x00, 0x00, 0x4E, 0x73]);
    rom
}

fn run(md: &mut MegaDrive, frames: u32) -> Vec<i16> {
    let input = InputState::new();
    let mut audio = Vec::new();
    for _ in 0..frames {
        md.run_frame(&input);
        md.drain_audio(&mut audio);
    }
    audio
}

#[test]
fn boots_and_writes_vram() {
    let mut md = MegaDrive::from_bytes(&rom_vdp()).unwrap();
    run(&mut md, 2);
    assert_eq!(md.bus().vdp.memory().vram[0], 0x12);
    assert_eq!(md.frame().width(), 320);
}

#[test]
fn frame_takes_262_lines_ntsc() {
    let mut md = MegaDrive::from_bytes(&rom_vdp()).unwrap();
    run(&mut md, 1);
    let start = md.bus().vdp.current_line();
    run(&mut md, 1);
    assert_eq!(md.bus().vdp.current_line(), start);
    assert_eq!(md.bus().vdp.lines_per_frame(), 262);
    assert_eq!(md.info().frame_rate as u32, 59);
}

#[test]
fn vint_reaches_68000_once_per_frame() {
    let mut md = MegaDrive::from_bytes(&rom_vdp()).unwrap();
    run(&mut md, 5);
    let count = md.bus().work_ram[1..4]
        .iter()
        .fold(0u32, |a, &b| a << 8 | u32::from(b));
    let hi = md.bus().work_ram[0];
    assert_eq!(hi, 0);
    assert!((3..=5).contains(&count), "count {count}");
}

#[test]
fn z80_runs_without_busreq() {
    let mut md = MegaDrive::from_bytes(&rom_vdp()).unwrap();
    // Release reset: write 0x0100 to $A11200 through the bus.
    use crate::m68k::bus::M68kBus;
    md.bus_mut().write16(0xA1_1200, 0x0100);
    // Z80 program: ld a,1 ; ld (0x10),a ; jr $
    md.bus_mut().z80_ram[..7].copy_from_slice(&[0x3E, 0x01, 0x32, 0x10, 0x00, 0x18, 0xFE]);
    run(&mut md, 1);
    assert_eq!(md.bus().z80_ram[0x10], 1);
    assert!(md.z80().pc() >= 5);
}

#[test]
fn deterministic() {
    let go = || {
        let mut md = MegaDrive::from_bytes(&rom_vdp()).unwrap();
        let a = run(&mut md, 4);
        (md.frame().crc32(), a)
    };
    assert_eq!(go(), go());
}

#[test]
fn state_round_trip_midgame() {
    let mut a = MegaDrive::from_bytes(&rom_vdp()).unwrap();
    run(&mut a, 3);
    let st = a.save_state();
    let mut b = MegaDrive::from_bytes(&rom_vdp()).unwrap();
    b.load_state(&st).unwrap();
    let (aa, ab) = (run(&mut a, 3), run(&mut b, 3));
    assert_eq!(aa, ab);
    assert_eq!(a.frame().crc32(), b.frame().crc32());
    assert_eq!(a.save_state(), b.save_state());
}

#[test]
fn state_rejects_other_region() {
    let rom = RomImage::new("r", SystemKind::MegaDrive, rom_vdp()).unwrap();
    let a = MegaDrive::new(&rom).unwrap();
    let mut pal = MegaDrive::with_region(&rom, MdRegion::EuropePal).unwrap();
    assert!(pal.load_state(&a.save_state()).is_err());
    assert_eq!(pal.region(), MdRegion::EuropePal);
}

#[test]
fn region_detection() {
    assert_eq!(
        MegaDrive::from_bytes(&rom_with(&[], b'E'))
            .unwrap()
            .region(),
        MdRegion::EuropePal
    );
    assert_eq!(
        MegaDrive::from_bytes(&rom_with(&[], b'J'))
            .unwrap()
            .region(),
        MdRegion::JapanNtsc
    );
    assert_eq!(
        MegaDrive::from_bytes(&rom_with(&[], b'U'))
            .unwrap()
            .region(),
        MdRegion::UsaNtsc
    );
}

#[test]
fn battery_dirty_and_reset_keeps_sram() {
    let mut rom = rom_with(&[], b'U');
    rom[0x1B0..0x1B2].copy_from_slice(b"RA");
    rom[0x1B2] = 0xF8;
    rom[0x1B3] = 0x20;
    rom[0x1B4..0x1B8].copy_from_slice(&0x20_0001u32.to_be_bytes());
    rom[0x1B8..0x1BC].copy_from_slice(&0x20_3FFFu32.to_be_bytes());
    let mut md = MegaDrive::from_bytes(&rom).unwrap();
    assert!(!md.take_battery_dirty());
    use crate::m68k::bus::M68kBus;
    md.bus_mut().write8(0x20_0001, 0x5A);
    assert!(md.take_battery_dirty());
    assert!(!md.take_battery_dirty());
    md.reset();
    assert_eq!(md.battery_ram().map(|r| r[0]), Some(0x5A));
}
