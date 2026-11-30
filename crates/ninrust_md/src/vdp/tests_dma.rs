//! Tests for the DMA engines.

use super::Vdp;

fn set_reg(v: &mut Vdp, reg: u16, val: u16) {
    v.write_control(0x8000 | (reg << 8) | val);
}

fn dma_command(v: &mut Vdp, code: u16, addr: u16) {
    v.write_control(((code & 3) << 14) | (addr & 0x3FFF));
    v.write_control(((code >> 2) << 4) | (addr >> 14));
}

fn setup(v: &mut Vdp, len: u16, src_lo: u8, src_mid: u8, mode: u8) {
    set_reg(v, 1, 0x74);
    set_reg(v, 15, 1);
    set_reg(v, 19, len & 0xFF);
    set_reg(v, 20, len >> 8);
    set_reg(v, 21, u16::from(src_lo));
    set_reg(v, 22, u16::from(src_mid));
    set_reg(v, 23, u16::from(mode));
}

#[test]
fn fill_writes_first_byte_and_fills() {
    let mut v = Vdp::new(false);
    setup(&mut v, 4, 0, 0, 0x80);
    dma_command(&mut v, 0x21, 0x0100); // VRAM write + DMA
    assert!(v.take_dma_request().is_none());
    v.write_data(0xAB00);
    assert_eq!(v.memory().vram[0x100], 0xAB);
    for a in 0x101..0x105 {
        assert_eq!(v.memory().vram[a], 0xAB, "byte {a:#x}");
    }
    assert_eq!(v.memory().vram[0x105], 0);
}

#[test]
fn copy_vram_to_vram() {
    let mut v = Vdp::new(false);
    v.memory_mut().vram[0x20..0x24].copy_from_slice(&[1, 2, 3, 4]);
    setup(&mut v, 4, 0x20, 0, 0xC0);
    dma_command(&mut v, 0x30, 0x0200);
    assert_eq!(&v.memory().vram[0x200..0x204], &[1, 2, 3, 4]);
}

#[test]
fn cpu_to_vram_dma_request_and_words() {
    let mut v = Vdp::new(false);
    setup(&mut v, 3, 0x00, 0x10, 0x00);
    set_reg(&mut v, 15, 2);
    dma_command(&mut v, 0x21, 0x0040);
    let req = v.take_dma_request();
    assert_eq!(req.map(|r| (r.source, r.words)), Some((0x2000, 3)));
    assert!(v.take_dma_request().is_none());
    for w in [0x1111, 0x2222, 0x3333] {
        v.dma_write_word(w);
    }
    assert_eq!(v.memory().vram[0x40], 0x11);
    assert_eq!(v.memory().vram[0x41], 0x11);
    assert_eq!(v.memory().vram[0x44], 0x33);
}

#[test]
fn dma_bit_in_status_and_stall() {
    let mut v = Vdp::new(false);
    setup(&mut v, 64, 0, 0, 0x00);
    set_reg(&mut v, 1, 0x34);
    dma_command(&mut v, 0x21, 0);
    assert!(v.take_dma_request().is_some());
    assert_ne!(v.read_status(0) & 2, 0);
    // Display off: 205 bytes per line; 128 bytes fit in one line.
    assert_eq!(v.dma_stall_cycles(64), 3420 / 7);
    v.start_line();
    assert_eq!(v.read_status(0) & 2, 0);
}
