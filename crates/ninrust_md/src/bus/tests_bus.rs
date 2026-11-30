use super::*;
use crate::io::button;
use crate::m68k::bus::M68kBus;
use crate::z80::Z80Bus;
use ninrust_core::state_format::{StateReader, StateWriter};

fn make_bus(pal: bool) -> Bus {
    let mut rom = vec![0u8; 0x10_0000];
    for (i, b) in rom.iter_mut().enumerate().skip(0x200) {
        *b = (i.wrapping_mul(7).wrapping_add(3)) as u8;
    }
    rom[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    rom[0x190..0x193].copy_from_slice(b"J6 ");
    rom[0x1F0] = if pal { b'E' } else { b'U' };
    Bus::new(Cartridge::new(&rom).unwrap(), pal)
}

use crate::cart::Cartridge;

fn vdp_reg(bus: &mut Bus, reg: u16, value: u16) {
    bus.write16(0xC0_0004, 0x8000 | reg << 8 | value);
}

#[test]
fn work_ram_and_mirror() {
    let mut b = make_bus(false);
    b.write16(0xFF_0010, 0x1234);
    assert_eq!(b.read16(0xFF_0010), 0x1234);
    assert_eq!(b.read8(0xFF_0011), 0x34);
    assert_eq!(b.read16(0xE1_0010), 0x1234);
    b.write8(0xE0_0020, 0x99);
    assert_eq!(b.read8(0xFF_0020), 0x99);
    assert_eq!(b.read8(0x50_0000), 0);
}

#[test]
fn rom_reads() {
    let mut b = make_bus(false);
    assert_eq!(b.read8(0x100), b'S');
    assert_eq!(b.read16(0x100), 0x5345);
}

#[test]
fn z80_space_needs_bus_request() {
    let mut b = make_bus(false);
    b.write16(0xA1_1200, 0x100); // release reset
    b.write8(0xA0_0010, 0x55);
    assert_eq!(b.read8(0xA0_0010), 0);
    assert!(b.z80_running());
    assert_eq!(b.read16(0xA1_1100) & 0x100, 0x100);
    b.write16(0xA1_1100, 0x100);
    assert!(b.z80_busreq() && !b.z80_running());
    assert_eq!(b.read8(0xA1_1100) & 1, 0);
    b.write8(0xA0_0010, 0x55);
    assert_eq!(b.read8(0xA0_0010), 0x55);
    assert_eq!(b.read16(0xA0_0010), 0x5555);
    assert_eq!(b.read8(0xA0_2010), 0x55); // mirror
    b.write16(0xA0_0020, 0xAB12);
    assert_eq!(b.z80_ram[0x20], 0xAB);
    b.write16(0xA1_1100, 0);
    assert!(b.z80_running());
    assert_eq!(b.read8(0xA1_1100) & 1, 1);
}

#[test]
fn reset_line() {
    let mut b = make_bus(false);
    assert!(b.z80_reset_held());
    b.write16(0xA1_1200, 0x100);
    assert!(!b.z80_reset_held());
    b.write16(0xA1_1200, 0);
    assert!(b.z80_reset_held() && b.take_z80_reset_request());
    assert!(!b.take_z80_reset_request());
}

#[test]
fn z80_bank_register_and_rom_window() {
    let mut b = make_bus(false);
    // Bank 0x002: nine bits, LSB first.
    for bit in [0, 1, 0, 0, 0, 0, 0, 0, 0] {
        b.z80_view().write(0x6000, bit);
    }
    let expect = b.cart.read8(0x1_0000 + 0x0010);
    assert_eq!(b.bank, 2);
    assert_eq!(b.z80_view().read(0x8010), expect);
    assert_eq!(b.z80_view().read(0xFFF0), b.cart.read8(0x1_7FF0));
    // Work RAM through the window (bank 0x1FF -> 0xFF8000).
    b.write8(0xFF_8000, 0x77);
    for _ in 0..9 {
        b.z80_view().write(0x6000, 1);
    }
    assert_eq!(b.bank, 0x1FF);
    assert_eq!(b.z80_view().read(0x8000), 0x77);
    b.z80_view().write(0x8001, 0x42);
    assert_eq!(b.read8(0xFF_8001), 0x42);
}

#[test]
fn z80_local_map() {
    let mut b = make_bus(false);
    let mut v = b.z80_view();
    v.write(0x0005, 0x31);
    assert_eq!(v.read(0x2005), 0x31);
    v.write(0x7F11, 0x9F);
    v.write(0x4000, 0x22);
    assert_eq!(v.read(0x4000) & 0x80, 0);
    assert_eq!(v.port_in(0), 0xFF);
    assert!(!v.int_line());
    b.set_z80_int(true);
    assert!(b.z80_view().int_line());
}

#[test]
fn vdp_ports_and_psg() {
    let mut b = make_bus(false);
    vdp_reg(&mut b, 15, 2);
    b.write16(0xC0_0004, 0x4000);
    b.write16(0xC0_0004, 0x0000);
    b.write16(0xC0_0000, 0xBEEF);
    assert_eq!(b.vdp.memory().read_vram_word(0), 0xBEEF);
    // Mirror every 0x20 bytes.
    b.write16(0xD0_0004, 0x0000);
    b.write16(0xD0_0004, 0x0000);
    assert_eq!(b.read16(0xC0_0004) & 1, 0); // NTSC status bit 0
    let _ = b.read16(0xC0_0008);
    b.write8(0xC0_0011, 0x90); // PSG volume latch
    b.write16(0xC0_0018, 0x1234); // no effect
    assert_eq!(b.read16(0xC0_001C), 0);
}

#[test]
fn version_register_regions() {
    let mut ntsc = make_bus(false);
    assert_eq!(ntsc.read8(0xA1_0001), 0xA0);
    assert_eq!(ntsc.read16(0xA1_0000), 0x00A0);
    let mut pal = make_bus(true);
    assert_eq!(pal.read8(0xA1_0001), 0xE0);
}

#[test]
fn pad_through_bus_with_six_button_header() {
    let mut b = make_bus(false);
    b.io.set_buttons(0, button::A | button::START);
    b.write8(0xA1_0009, 0x40);
    b.write8(0xA1_0003, 0x00);
    assert_eq!(b.read8(0xA1_0003) & 0x30, 0);
    b.write8(0xA1_0003, 0x40);
    assert_eq!(b.read8(0xA1_0003) & 0x30, 0x30);
    for _ in 0..3 {
        b.write8(0xA1_0003, 0x00);
        b.write8(0xA1_0003, 0x40);
    }
    b.write8(0xA1_0003, 0x00);
    assert_eq!(b.read8(0xA1_0003) & 0x0F, 0x0F);
}

#[test]
fn dma_68k_to_vram() {
    let mut b = make_bus(false);
    for i in 0..8u32 {
        b.write16(0xFF_0000 + i * 2, 0x1111 * (i as u16 + 1));
    }
    vdp_reg(&mut b, 1, 0x54);
    vdp_reg(&mut b, 15, 2);
    vdp_reg(&mut b, 19, 8);
    vdp_reg(&mut b, 20, 0);
    vdp_reg(&mut b, 21, 0);
    vdp_reg(&mut b, 22, 0x80);
    vdp_reg(&mut b, 23, 0x7F);
    b.write16(0xC0_0004, 0x4000);
    b.write16(0xC0_0004, 0x0080);
    for i in 0..8u16 {
        assert_eq!(b.vdp.memory().read_vram_word(i * 2), 0x1111 * (i + 1));
    }
    assert!(b.take_stall_cycles() > 0);
    assert_eq!(b.take_stall_cycles(), 0);
}

#[test]
fn line_position_and_interrupts() {
    let mut b = make_bus(false);
    b.advance(100);
    assert_eq!(b.mclk_in_line(), 700);
    b.begin_line();
    assert_eq!(b.mclk_in_line(), 0);
    assert_eq!(b.interrupt_level(), 0);
}

#[test]
fn state_roundtrip() {
    let mut b = make_bus(false);
    b.write16(0xFF_0000, 0xCAFE);
    b.write16(0xA1_1100, 0x100);
    b.write8(0xA0_0001, 9);
    b.advance(50);
    vdp_reg(&mut b, 1, 0x44);
    let mut w = StateWriter::new();
    b.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut o = make_bus(false);
    o.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(o.read16(0xFF_0000), 0xCAFE);
    assert!(o.z80_busreq());
    assert_eq!(o.z80_ram[1], 9);
    assert_eq!(o.mclk_in_line(), 350);
    let mut w2 = StateWriter::new();
    o.save_state(&mut w2);
    assert_eq!(bytes, w2.into_bytes());
}

#[test]
fn busack_bit_for_all_busreq_reset_combinations() {
    let mut b = make_bus(false);
    // BUSREQ clear, RESET held (power-on state): not granted, bit 0 = 1.
    assert!(!b.z80_busreq() && b.z80_reset_held());
    assert_eq!(b.read8(0xA1_1100), 1);
    assert_eq!(b.read16(0xA1_1100), 0x0100);
    // BUSREQ set, RESET held: the held Z80 never acknowledges, bit 0 = 1.
    b.write16(0xA1_1100, 0x100);
    assert_eq!(b.read8(0xA1_1100), 1);
    assert_eq!(b.read16(0xA1_1100), 0x0100);
    // BUSREQ set, RESET released: granted, bit 0 = 0.
    b.write16(0xA1_1200, 0x100);
    assert_eq!(b.read8(0xA1_1100), 0);
    assert_eq!(b.read16(0xA1_1100), 0);
    // BUSREQ clear, RESET released: Z80 running, bit 0 = 1.
    b.write16(0xA1_1100, 0);
    assert_eq!(b.read8(0xA1_1100), 1);
    assert_eq!(b.read16(0xA1_1100), 0x0100);
}

#[test]
fn z80_ram_accessible_while_reset_held() {
    let mut b = make_bus(false);
    assert!(b.z80_reset_held() && !b.z80_busreq());
    b.write8(0xA0_0040, 0x5A);
    b.write16(0xA0_0042, 0x1234);
    assert_eq!(b.z80_ram[0x40], 0x5A);
    assert_eq!(b.z80_ram[0x42], 0x12);
    assert_eq!(b.read8(0xA0_0040), 0x5A);
    assert_eq!(b.read16(0xA0_0042), 0x1212);
    // The bit-0 poll still reports "not granted" while the window is usable.
    assert_eq!(b.read8(0xA1_1100), 1);
}
