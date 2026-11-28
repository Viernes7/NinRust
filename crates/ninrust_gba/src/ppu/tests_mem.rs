use super::Ppu;
use ninrust_core::state_format::{StateReader, StateWriter};

#[test]
fn vram_byte_write_bg_vs_obj() {
    let mut p = Ppu::new();
    p.vram_write8(0x0600_0001, 0xAB);
    assert_eq!(p.vram_read16(0x0600_0000), 0xABAB);
    p.vram_write8(0x0601_0000, 0xCD); // OBJ area in mode 0
    assert_eq!(p.vram_read16(0x0601_0000), 0);
    p.write_io16(0, 3);
    p.vram_write8(0x0601_0000, 0xCD); // BG area in mode 3
    assert_eq!(p.vram_read16(0x0601_0000), 0xCDCD);
    p.vram_write8(0x0601_4000, 0xEE);
    assert_eq!(p.vram_read16(0x0601_4000), 0);
}

#[test]
fn vram_mirror_and_widths() {
    let mut p = Ppu::new();
    p.vram_write32(0x0601_0000, 0x1122_3344);
    assert_eq!(p.vram_read32(0x0601_8000), 0x1122_3344);
    assert_eq!(p.vram_read32(0x0603_0000), 0x1122_3344);
    assert_eq!(p.vram_read8(0x0601_0001), 0x33);
    assert_eq!(p.vram().len(), 0x18000);
}

#[test]
fn palette_and_oam_quirks() {
    let mut p = Ppu::new();
    p.pal_write8(0x0500_0003, 0x7F);
    assert_eq!(p.pal_read16(0x0500_0002), 0x7F7F);
    p.pal_write32(0x0500_0010, 0xAABB_CCDD);
    assert_eq!(p.pal_read16(0x0500_0412), 0xAABB);
    p.oam_write8(0x0700_0000, 0x55);
    assert_eq!(p.oam_read8(0x0700_0000), 0);
    p.oam_write16(0x0700_0002, 0x1234);
    assert_eq!(p.oam_read32(0x0700_0000), 0x1234_0000);
}

#[test]
fn state_round_trip() {
    let mut p = Ppu::new();
    p.vram_write16(0x0600_0100, 0xBEEF);
    p.pal_write16(0x0500_0004, 0x1234);
    p.write_io16(0x08, 0x0C84);
    p.write_io16(0x28, 0x1234);
    p.step(300_000);
    let mut w = StateWriter::new();
    p.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut q = Ppu::new();
    assert!(q.load_state(&mut StateReader::new(&bytes)).is_ok());
    assert_eq!(q.vram_read16(0x0600_0100), 0xBEEF);
    assert_eq!(q.pal_read16(0x0500_0004), 0x1234);
    assert_eq!(q.read_io16(0x08), p.read_io16(0x08));
    assert_eq!((q.vcount(), q.line_cycle()), (p.vcount(), p.line_cycle()));
    assert_eq!(q.frame_count(), p.frame_count());
    assert_eq!(q.ref_x, p.ref_x);
}

#[test]
fn io_access_rules() {
    let mut p = Ppu::new();
    p.write_io8(0x00, 0x03);
    p.write_io8(0x01, 0x04);
    assert_eq!(p.read_io16(0), 0x0403);
    p.write_io16(0x10, 0x1FF);
    assert_eq!(p.read_io16(0x10), 0);
    assert_eq!(p.bg_hofs(0), 0x1FF);
    p.write_io16(0x06, 5);
    assert_eq!(p.read_io16(0x06), 0);
    assert_eq!(p.read_io16(0x58), 0);
}
