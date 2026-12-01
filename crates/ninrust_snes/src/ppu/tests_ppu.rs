use ninrust_core::state_format::{StateReader, StateWriter};

use super::Ppu;

fn ppu() -> Ppu {
    Ppu::new(false)
}

fn set_vmadd(p: &mut Ppu, a: u16) {
    p.write(0x16, a as u8);
    p.write(0x17, (a >> 8) as u8);
}

#[test]
fn vmain_increment_after_low_and_high() {
    let mut p = ppu();
    p.write(0x15, 0x00);
    set_vmadd(&mut p, 0x100);
    p.write(0x18, 0x11);
    assert_eq!(p.mem().vmadd, 0x101);
    p.write(0x19, 0x22);
    assert_eq!(p.mem().vmadd, 0x101);
    assert_eq!(p.mem().vram[0x101], 0x2200);
    p.write(0x15, 0x80);
    set_vmadd(&mut p, 0x200);
    p.write(0x18, 0x33);
    assert_eq!(p.mem().vmadd, 0x200);
    p.write(0x19, 0x44);
    assert_eq!(p.mem().vmadd, 0x201);
    assert_eq!(p.mem().vram[0x200], 0x4433);
}

#[test]
fn vmain_steps() {
    for (bits, step) in [(0u8, 1u16), (1, 32), (2, 128), (3, 128)] {
        let mut p = ppu();
        p.write(0x15, 0x80 | bits);
        set_vmadd(&mut p, 0);
        p.write(0x19, 1);
        assert_eq!(p.mem().vmadd, step);
    }
}

#[test]
fn vmain_remap_8bit() {
    let mut p = ppu();
    p.write(0x15, 0x84);
    set_vmadd(&mut p, 0x0021);
    p.write(0x19, 0xAB);
    // low five bits rotate above the top three: 0x21 -> 0x09
    assert_eq!(p.mem().vram[0x09] >> 8, 0xAB);
}

#[test]
fn vram_read_uses_prefetch() {
    let mut p = ppu();
    p.write(0x15, 0x80);
    set_vmadd(&mut p, 0x10);
    p.write(0x18, 0x01);
    p.write(0x19, 0x02);
    p.write(0x18, 0x03);
    p.write(0x19, 0x04);
    set_vmadd(&mut p, 0x10);
    assert_eq!(p.read(0x39, 0), 0x01);
    assert_eq!(p.read(0x3A, 0), 0x02);
    assert_eq!(p.read(0x39, 0), 0x03);
    assert_eq!(p.read(0x3A, 0), 0x04);
}

#[test]
fn oam_low_pairs_and_high_table() {
    let mut p = ppu();
    p.write(0x02, 0);
    p.write(0x03, 0);
    p.write(0x04, 0xAA);
    assert_eq!(p.mem().oam[0], 0);
    p.write(0x04, 0xBB);
    assert_eq!(p.mem().oam[0], 0xAA);
    assert_eq!(p.mem().oam[1], 0xBB);
    p.write(0x02, 0x00);
    p.write(0x03, 0x01);
    p.write(0x04, 0x5A);
    assert_eq!(p.mem().oam[512], 0x5A);
    p.write(0x02, 0);
    p.write(0x03, 0);
    assert_eq!(p.read(0x38, 0), 0xAA);
    assert_eq!(p.read(0x38, 0), 0xBB);
}

#[test]
fn oam_rotation_and_vblank_reload() {
    let mut p = ppu();
    p.write(0x02, 0x08);
    p.write(0x03, 0x80);
    assert_eq!(p.mem().oam_first_sprite(), 4);
    p.write(0x04, 1);
    p.start_vblank();
    assert_eq!(p.mem().oam_addr, 0x10);
}

#[test]
fn cgram_pairs() {
    let mut p = ppu();
    p.write(0x21, 5);
    p.write(0x22, 0x34);
    assert_eq!(p.mem().cgram[5], 0);
    p.write(0x22, 0xFF);
    assert_eq!(p.mem().cgram[5], 0x7F34);
    p.write(0x21, 5);
    assert_eq!(p.read(0x3B, 0x80), 0x34);
    assert_eq!(p.read(0x3B, 0x80), 0xFF);
}

#[test]
fn scroll_double_write() {
    let mut p = ppu();
    p.write(0x0D, 0x12);
    p.write(0x0D, 0x01);
    // high byte 1, low byte from the previous write with the low 3 bits masked, plus the previous high bits
    assert_eq!(p.regs().hofs(0), 0x112);
    p.write(0x0E, 0x34);
    p.write(0x0E, 0x02);
    assert_eq!(p.regs().bg_vofs[0], 0x234);
    p.write(0x0F, 0xFF);
    p.write(0x0F, 0xFF);
    assert_eq!(p.regs().hofs(1), 0x3FF);
}

/// Regression (Super Mario Kart title / driver select): the second write must
/// reuse the low 3 bits of the first byte, so a scroll with bit 2 set is
/// stored exactly. Truncating the register to 10 bits after the first write
/// made 0x2D read back as 0x29 and the background jittered backwards.
#[test]
fn scroll_double_write_keeps_low_bits() {
    let mut p = ppu();
    for want in 0u16..0x400 {
        p.write(0x0F, want as u8);
        p.write(0x0F, (want >> 8) as u8);
        assert_eq!(p.regs().hofs(1), want, "BG2HOFS {want:#x}");
    }
    // A monotonic scroll never goes backwards.
    let mut last = 0;
    for want in 0x20u16..0x60 {
        p.write(0x0D, want as u8);
        p.write(0x0D, 0);
        assert!(p.regs().hofs(0) >= last);
        last = p.regs().hofs(0);
    }
}

#[test]
fn mode7_registers_signed() {
    let mut p = ppu();
    p.write(0x1F, 0xFF);
    p.write(0x1F, 0x1F);
    assert_eq!(p.regs().m7x, -1);
    p.write(0x1B, 0x00);
    p.write(0x1B, 0x01);
    assert_eq!(p.regs().m7a, 0x100);
}

#[test]
fn mpy_signed() {
    let mut p = ppu();
    p.write(0x1B, 0x00);
    p.write(0x1B, 0x02); // M7A = 0x200
    p.write(0x1C, 0x00);
    p.write(0x1C, 0xFE); // high byte = -2
    let v = u32::from(p.read(0x34, 0))
        | u32::from(p.read(0x35, 0)) << 8
        | u32::from(p.read(0x36, 0)) << 16;
    assert_eq!(v, (-1024i32) as u32 & 0xFF_FFFF);
}

#[test]
fn slhv_double_read() {
    let mut p = ppu();
    p.latch_hv(0x123, 0x0A5);
    assert_eq!(p.read(0x3C, 0), 0x23);
    assert_eq!(p.read(0x3C, 0) & 1, 1);
    assert_eq!(p.read(0x3D, 0), 0xA5);
    assert_eq!(p.read(0x3F, 0) & 0x40, 0x40);
    assert_eq!(p.read(0x3F, 0) & 0x40, 0);
    assert_eq!(p.read(0x3C, 0), 0x23);
}

#[test]
fn stat78_pal_flag() {
    let mut ntsc = Ppu::new(false);
    let mut pal = Ppu::new(true);
    assert_eq!(ntsc.read(0x3F, 0) & 0x10, 0);
    assert_eq!(pal.read(0x3F, 0) & 0x10, 0x10);
}

#[test]
fn forced_blank_line_is_black() {
    let mut p = ppu();
    p.write(0x00, 0x80);
    p.write(0x21, 0);
    p.write(0x22, 0xFF);
    p.write(0x22, 0x7F);
    p.render_line(1);
    assert_eq!(p.frame().pixel(10, 0), Some([0, 0, 0, 255]));
}

#[test]
fn vblank_line_overscan() {
    let mut p = ppu();
    assert_eq!(p.vblank_line(), 225);
    p.write(0x33, 4);
    assert_eq!(p.vblank_line(), 240);
}

#[test]
fn state_round_trip() {
    let mut p = ppu();
    p.write(0x15, 0x81);
    set_vmadd(&mut p, 0x55);
    p.write(0x19, 0x77);
    p.write(0x0D, 5);
    p.write(0x21, 9);
    p.write(0x22, 1);
    p.write(0x32, 0xFF);
    p.latch_hv(7, 8);
    let mut w = StateWriter::new();
    p.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut q = ppu();
    let mut r = StateReader::new(&bytes);
    assert!(q.load_state(&mut r).is_ok());
    assert!(r.is_finished());
    let mut w2 = StateWriter::new();
    q.save_state(&mut w2);
    assert_eq!(bytes, w2.into_bytes());
    assert_eq!(q.mem().vram[0x55], 0x7700);
    assert_eq!(q.regs().fixed, [31, 31, 31]);
}
