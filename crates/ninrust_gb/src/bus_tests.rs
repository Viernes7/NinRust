//! Bus tests.

use super::*;
use crate::model::Model;

const DMG_STATE_LEN: usize = 16902;

fn bus() -> Bus {
    Bus::new(Cartridge::new(&vec![0u8; 0x8000]).expect("rom"), 48_000)
}

#[test]
fn echo_ram_mirrors_wram() {
    let mut b = bus();
    b.write(0xC123, 0x5A);
    assert_eq!(b.read(0xE123), 0x5A);
    b.write(0xFDFF, 0x11);
    assert_eq!(b.read(0xDDFF), 0x11);
}

#[test]
fn unusable_and_unmapped() {
    let mut b = bus();
    b.write(0xFEA0, 0x12);
    assert_eq!(b.read(0xFEA0), 0x00);
    assert_eq!(b.read(0xFF03), 0xFF);
    b.write(0xFF03, 0x12);
    assert_eq!(b.read(0xFF03), 0xFF);
    b.write(0xFF50, 1);
    assert_eq!(b.read(0xFF50), 0xFF);
}

#[test]
fn if_ie_hram() {
    let mut b = bus();
    assert_eq!(b.read(0xFF0F) & 0xE0, 0xE0);
    b.write(0xFF0F, 0xFF);
    assert_eq!(b.read(0xFF0F), 0xFF);
    b.write(0xFFFF, 0xA5);
    assert_eq!(b.read(0xFFFF), 0xA5);
    b.write(0xFF80, 7);
    b.write(0xFFFE, 9);
    assert_eq!((b.read(0xFF80), b.read(0xFFFE)), (7, 9));
}

#[test]
fn oam_dma_blocks_oam_reads() {
    let mut b = bus();
    // Turn the LCD off so the PPU never blocks OAM (modes 2/3) and the
    // test isolates the OAM DMA behaviour.
    b.write(0xFF40, 0x00);
    b.write(0xC000, 0x77);
    b.write(0xFF46, 0xC0);
    assert_eq!(b.read(0xFE00), 0xFF);
    for _ in 0..170 {
        b.tick();
    }
    assert_eq!(b.read(0xFE00), 0x77);
}

#[test]
fn save_load_round_trip() {
    let mut a = bus();
    a.write(0xC000, 0x42);
    a.write(0xFF80, 0x24);
    a.write(0xFFFF, 0x1F);
    a.write(0xFF07, 5);
    for _ in 0..100 {
        a.tick();
    }
    let mut w = StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = bus();
    let mut r = StateReader::new(&bytes);
    b.load_state(&mut r).expect("load");
    assert!(r.is_finished());
    assert_eq!(b.peek(0xC000), 0x42);
    assert_eq!(b.peek(0xFF80), 0x24);
    assert_eq!(b.peek(0xFFFF), 0x1F);
    assert_eq!(b.peek(0xFF05), a.peek(0xFF05));
    assert_eq!(b.cycles(), a.cycles());
}

fn cgb() -> Bus {
    Bus::with_model(
        Cartridge::new(&vec![0u8; 0x8000]).expect("rom"),
        48_000,
        Model::Cgb,
    )
}

fn ly(b: &Bus) -> u8 {
    b.ppu().read_register(0xFF44)
}

#[test]
fn dmg_state_length_unchanged() {
    let mut w = StateWriter::new();
    bus().save_state(&mut w);
    assert_eq!(w.into_bytes().len(), DMG_STATE_LEN);
}

#[test]
fn cgb_state_round_trip() {
    let mut a = cgb();
    a.write(0xFF70, 3);
    a.write(0xD000, 0x66);
    a.write(0xFF4D, 1);
    assert!(a.speed_switch());
    for _ in 0..50 {
        a.tick();
    }
    let mut w = StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = cgb();
    let mut r = StateReader::new(&bytes);
    b.load_state(&mut r).expect("load");
    assert!(r.is_finished());
    assert!(b.double_speed());
    assert_eq!(b.peek(0xD000), 0x66);
    assert_eq!(b.peek(0xFF70), 0xFB);
    assert_eq!(b.video_cycles(), a.video_cycles());
}

#[test]
fn cgb_wram_banking_and_echo() {
    let mut b = cgb();
    assert_eq!(b.read(0xFF70), 0xF9);
    for bank in 1..=7u8 {
        b.write(0xFF70, bank);
        b.write(0xD000, bank);
    }
    for bank in 1..=7u8 {
        b.write(0xFF70, bank);
        assert_eq!(b.read(0xD000), bank);
        assert_eq!(b.read(0xFF70), 0xF8 | bank);
    }
    b.write(0xFF70, 0);
    assert_eq!(b.read(0xFF70), 0xF9);
    b.write(0xFF70, 2);
    b.write(0xC010, 0x42);
    assert_eq!(b.read(0xE010), 0x42);
    assert_eq!(b.read(0xF000), b.read(0xD000));
    b.write(0xF001, 0x77);
    assert_eq!(b.read(0xD001), 0x77);
}

#[test]
fn dmg_ignores_cgb_registers() {
    let mut b = bus();
    for addr in [0xFF4Du16, 0xFF4F, 0xFF51, 0xFF55, 0xFF68, 0xFF6B, 0xFF70] {
        b.write(addr, 0x01);
        assert_eq!(b.read(addr), 0xFF, "{addr:#06X}");
    }
    assert!(!b.speed_switch());
}

#[test]
fn key1_and_speed_switch() {
    let mut b = cgb();
    assert_eq!(b.read(0xFF4D), 0x7E);
    assert!(!b.speed_switch());
    b.write(0xFF4D, 1);
    assert_eq!(b.read(0xFF4D), 0x7F);
    assert!(b.speed_switch());
    assert!(b.double_speed());
    assert_eq!(b.read(0xFF4D), 0xFE);
    b.write(0xFF4D, 1);
    assert!(b.speed_switch());
    assert!(!b.double_speed());
    for addr in [0xFF4Cu16, 0xFF56, 0xFF6C, 0xFF72, 0xFF77] {
        b.write(addr, 0);
        assert_eq!(b.read(addr), 0xFF);
    }
}

#[test]
fn double_speed_halves_video_rate() {
    let mut n = cgb();
    let start = ly(&n);
    for _ in 0..114 {
        n.tick();
    }
    assert_eq!(ly(&n), (start + 1) % 154);
    assert_eq!(n.video_cycles(), n.cycles());

    let mut d = cgb();
    d.write(0xFF4D, 1);
    assert!(d.speed_switch());
    let (start, c0, v0) = (ly(&d), d.cycles(), d.video_cycles());
    for _ in 0..228 {
        d.tick();
    }
    assert_eq!(ly(&d), (start + 1) % 154);
    assert_eq!(d.cycles() - c0, 228);
    assert_eq!(d.video_cycles() - v0, 114);
}

fn fill_wram(b: &mut Bus, n: u16) {
    for i in 0..n {
        b.write(0xC000 + i, (i as u8).wrapping_add(1));
    }
}

fn setup_dma(b: &mut Bus, blocks_reg: u8) {
    b.write(0xFF51, 0xC0);
    b.write(0xFF52, 0x00);
    b.write(0xFF53, 0x00);
    b.write(0xFF54, 0x00);
    b.write(0xFF55, blocks_reg);
}

#[test]
fn general_purpose_hdma_copies_and_stalls() {
    let mut b = cgb();
    b.write(0xFF40, 0x00);
    fill_wram(&mut b, 32);
    b.write(0xFF51, 0xC0);
    b.write(0xFF52, 0x0F);
    b.write(0xFF53, 0xE0);
    b.write(0xFF54, 0x05);
    let before = b.cycles();
    b.write(0xFF55, 0x01);
    assert_eq!(b.cycles() - before, 1 + 16);
    for i in 0..32u16 {
        assert_eq!(b.ppu().read_vram(0x8000 + i), (i as u8).wrapping_add(1));
    }
    assert_eq!(b.read(0xFF55), 0xFF);
    assert_eq!(b.read(0xFF51), 0xFF);
}

#[test]
fn hdma5_read_values_and_cancel() {
    let mut b = cgb();
    assert_eq!(b.read(0xFF55), 0xFF);
    // LCD on: an H-blank transfer stays pending; 4 blocks => reads 3.
    b.write(0xFF55, 0x83);
    assert_eq!(b.read(0xFF55) & 0x80, 0);
    b.write(0xFF55, 0x00);
    let v = b.read(0xFF55);
    assert_eq!(v & 0x80, 0x80);
    assert!(v & 0x7F <= 3);
}

#[test]
fn hdma_with_lcd_off_copies_first_block() {
    let mut b = cgb();
    b.write(0xFF40, 0x00);
    fill_wram(&mut b, 16);
    setup_dma(&mut b, 0x81);
    assert_eq!(b.ppu().read_vram(0x8000), 1);
    assert_eq!(b.read(0xFF55), 0x00);
}

#[test]
fn hblank_hdma_one_block_per_line() {
    let mut b = cgb();
    fill_wram(&mut b, 64);
    setup_dma(&mut b, 0x83);
    for _ in 0..114 * 6 {
        b.tick();
    }
    assert_eq!(b.read(0xFF55), 0xFF);
    b.write(0xFF40, 0x00);
    for i in 0..64u16 {
        assert_eq!(b.ppu().read_vram(0x8000 + i), (i as u8).wrapping_add(1));
    }
}
