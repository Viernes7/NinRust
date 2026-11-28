//! $2004 reads while rendering follow the sprite pipeline's bus.

use super::Ppu;
use super::test_bus::TestBus;

/// A rendering PPU on `line` whose next dot is `dot - 3` shifted so that the
/// read sees pipeline dot `dot` (the read delay is part of the model).
fn at(ppu: &mut Ppu, line: u16, dot: u16) {
    ppu.mask = 0x18;
    ppu.scanline = line;
    ppu.dot = dot + 3;
}

fn read(ppu: &mut Ppu) -> u8 {
    let mut bus = TestBus::new();
    ppu.cpu_read(0x2004, &mut bus)
}

fn ppu_with_sprites() -> Ppu {
    let mut ppu = Ppu::new();
    ppu.oam.fill(0xFF);
    // Sprite 0 on line 30 (Y compared against the current line), then tile,
    // attributes (bits 2-4 set) and X.
    ppu.oam[..4].copy_from_slice(&[0x1E, 0x2A, 0x3F, 0xD8]);
    ppu.oam[4..8].copy_from_slice(&[0x80, 0x11, 0x01, 0x40]);
    ppu
}

#[test]
fn clear_phase_reads_ff() {
    let mut ppu = ppu_with_sprites();
    at(&mut ppu, 30, 40);
    assert_eq!(read(&mut ppu), 0xFF);
}

#[test]
fn evaluation_phase_reads_primary_oam() {
    let mut ppu = ppu_with_sprites();
    // Dots 65/66 read Y of sprite 0; the next reads copy its other bytes.
    at(&mut ppu, 30, 65);
    assert_eq!(read(&mut ppu), 0x1E);
    at(&mut ppu, 30, 66);
    assert_eq!(read(&mut ppu), 0x1E);
    at(&mut ppu, 30, 67);
    assert_eq!(read(&mut ppu), 0x2A);
    at(&mut ppu, 30, 71);
    assert_eq!(read(&mut ppu), 0xD8);
    // Sprite 1 is out of range: only its Y is read.
    at(&mut ppu, 30, 73);
    assert_eq!(read(&mut ppu), 0x80);
}

#[test]
fn fetch_phase_reads_secondary_oam_per_slot() {
    let mut ppu = ppu_with_sprites();
    ppu.scanline = 30;
    ppu.mask = 0x18;
    ppu.sec_oam = [0xFF; 32];
    ppu.sec_oam[..4].copy_from_slice(&[0x1E, 0x2A, 0x3F, 0xD8]);
    // Slot 0: Y, tile, attributes (masked), X, then X four more times.
    for (dot, expect) in [
        (257, 0x1E),
        (258, 0x2A),
        (259, 0x3F & 0xE3),
        (260, 0xD8),
        (261, 0xD8),
        (264, 0xD8),
        // Empty slots read $FF.
        (265, 0xFF),
        (320, 0xFF),
    ] {
        at(&mut ppu, 30, dot);
        assert_eq!(read(&mut ppu), expect, "dot {dot}");
    }
}

#[test]
fn end_of_line_reads_first_secondary_byte() {
    let mut ppu = ppu_with_sprites();
    ppu.scanline = 30;
    ppu.mask = 0x18;
    ppu.sec_oam = [0xFF; 32];
    ppu.sec_oam[0] = 0x17;
    for dot in [321, 330, 340] {
        at(&mut ppu, 30, dot);
        assert_eq!(read(&mut ppu), 0x17, "dot {dot}");
    }
}

#[test]
fn reads_outside_rendering_use_oamaddr() {
    let mut ppu = ppu_with_sprites();
    ppu.oam_addr = 2;
    ppu.mask = 0;
    ppu.scanline = 30;
    ppu.dot = 100;
    assert_eq!(read(&mut ppu), 0x3F & 0xE3);
    // Vertical blank with rendering on still reads OAM directly.
    ppu.mask = 0x18;
    ppu.scanline = 245;
    ppu.oam_addr = 3;
    assert_eq!(read(&mut ppu), 0xD8);
}
