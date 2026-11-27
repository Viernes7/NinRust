//! MMC5 tests: nametables, extended attributes, scanline IRQ, split.

use super::Mmc5;
use super::tests::{setup, w};
use crate::mapper::board::Board;
use crate::mapper::memory::CartMemory;
use crate::ppu::bus::FetchKind;

fn nt(m: &mut Mmc5, mem: &mut CartMemory, addr: u16, kind: FetchKind) -> u8 {
    m.notify_address(addr);
    m.nametable_read(mem, addr, kind)
}

fn pat(m: &mut Mmc5, mem: &mut CartMemory, addr: u16) -> u8 {
    m.notify_address(addr);
    m.chr_read(mem, addr, FetchKind::Background)
}

/// Dots 337 and 339 of the previous line (two reads of tile 2's address).
fn lead_in(m: &mut Mmc5, mem: &mut CartMemory) {
    nt(m, mem, 0x2002, FetchKind::Background);
    nt(m, mem, 0x2002, FetchKind::Background);
}

/// One rendered line: tiles 2-31, sprites, prefetch of tiles 0-1, then the
/// two dummy reads that precede the next line.
fn line(m: &mut Mmc5, mem: &mut CartMemory) {
    for t in (2..32).chain(0..2) {
        if t == 0 {
            for _ in 0..8 {
                nt(m, mem, 0x2000, FetchKind::Sprite);
                nt(m, mem, 0x2000, FetchKind::Sprite);
                m.notify_address(0x1000);
                m.notify_address(0x1008);
            }
        }
        nt(m, mem, 0x2000 + t, FetchKind::Background);
        nt(m, mem, 0x23C0 + t / 4, FetchKind::Background);
        pat(m, mem, 0x0000);
        pat(m, mem, 0x0008);
    }
    lead_in(m, mem);
}

#[test]
fn nametable_quadrants_map_ciram_exram_and_fill() {
    let (mut m, mut mem) = setup();
    // $2000 -> CIRAM 0, $2400 -> CIRAM 1, $2800 -> ExRAM, $2C00 -> fill.
    w(&mut m, &mut mem, 0x5105, 0b11_10_01_00);
    w(&mut m, &mut mem, 0x5106, 0x3C);
    w(&mut m, &mut mem, 0x5107, 0b10);
    m.nametable_write(&mut mem, 0x2005, 0x11);
    m.nametable_write(&mut mem, 0x2405, 0x22);
    m.nametable_write(&mut mem, 0x2805, 0x33);
    assert_eq!(mem.ciram.get(5).copied(), Some(0x11));
    assert_eq!(mem.ciram.get(0x405).copied(), Some(0x22));
    let k = FetchKind::Cpu;
    assert_eq!(m.nametable_read(&mut mem, 0x2005, k), 0x11);
    assert_eq!(m.nametable_read(&mut mem, 0x2405, k), 0x22);
    assert_eq!(m.nametable_read(&mut mem, 0x2805, k), 0x33);
    assert_eq!(m.nametable_read(&mut mem, 0x2C05, k), 0x3C);
    assert_eq!(m.nametable_read(&mut mem, 0x2FC0, k), 0xAA);
    w(&mut m, &mut mem, 0x5104, 2);
    assert_eq!(
        m.nametable_read(&mut mem, 0x2805, k),
        0,
        "ExRAM mode 2 reads 0"
    );
}

#[test]
fn extended_attributes_replace_palette_and_pattern_bank() {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5104, 1);
    w(&mut m, &mut mem, 0x5130, 0);
    // Fill ExRAM through mode 2 first, then switch to mode 1.
    w(&mut m, &mut mem, 0x5104, 2);
    w(&mut m, &mut mem, 0x5C07, 0b10_000011);
    w(&mut m, &mut mem, 0x5104, 1);
    nt(&mut m, &mut mem, 0x2007, FetchKind::Background);
    let attr = nt(&mut m, &mut mem, 0x23C1, FetchKind::Background);
    assert_eq!(attr, 0b10_10_10_10);
    // 4 KiB bank 3 -> 1 KiB banks 12..15.
    assert_eq!(pat(&mut m, &mut mem, 0x0000), 12);
    assert_eq!(pat(&mut m, &mut mem, 0x0C08), 15);
    // Sprite pattern fetches stay on the normal banks.
    m.snoop_ppu_register(0x2000, 0x20);
    w(&mut m, &mut mem, 0x5101, 3);
    w(&mut m, &mut mem, 0x5120, 77);
    assert_eq!(m.chr_read(&mut mem, 0x0000, FetchKind::Sprite), 77);
}

fn irq_setup() -> (Mmc5, CartMemory) {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5203, 3);
    w(&mut m, &mut mem, 0x5204, 0x80);
    (m, mem)
}

#[test]
fn scanline_irq_fires_at_the_compare_line() {
    let (mut m, mut mem) = irq_setup();
    lead_in(&mut m, &mut mem);
    for n in 0..6u8 {
        line(&mut m, &mut mem);
        // The first read of each line is the third same-address read.
        assert_eq!(m.irq_pending(), n >= 3, "after line {n}");
    }
}

#[test]
fn status_read_acknowledges_and_reports_in_frame() {
    let (mut m, mut mem) = irq_setup();
    assert_eq!(m.cpu_read(&mut mem, 0x5204), Some(0));
    lead_in(&mut m, &mut mem);
    nt(&mut m, &mut mem, 0x2002, FetchKind::Background);
    assert_eq!(m.cpu_read(&mut mem, 0x5204), Some(0x40));
    for _ in 0..3 {
        m.notify_address(0);
        lead_in(&mut m, &mut mem);
        nt(&mut m, &mut mem, 0x2002, FetchKind::Background);
    }
    assert!(m.irq_pending());
    assert_eq!(m.cpu_read(&mut mem, 0x5204), Some(0xC0));
    assert!(!m.irq_pending());
    assert_eq!(m.cpu_read(&mut mem, 0x5204), Some(0x40));
}

#[test]
fn in_frame_clears_after_idle_cycles_and_on_vector_reads() {
    let (mut m, mut mem) = irq_setup();
    lead_in(&mut m, &mut mem);
    nt(&mut m, &mut mem, 0x2002, FetchKind::Background);
    m.cpu_cycle();
    m.cpu_cycle();
    assert_eq!(m.cpu_read(&mut mem, 0x5204), Some(0x40));
    m.cpu_cycle();
    assert_eq!(m.cpu_read(&mut mem, 0x5204), Some(0));
    // $FFFA read.
    lead_in(&mut m, &mut mem);
    nt(&mut m, &mut mem, 0x2002, FetchKind::Background);
    assert_eq!(m.cpu_read(&mut mem, 0x5204), Some(0x40));
    let _ = m.cpu_read(&mut mem, 0xFFFA);
    assert_eq!(m.cpu_read(&mut mem, 0x5204), Some(0));
    // Rendering disabled through PPUMASK.
    lead_in(&mut m, &mut mem);
    nt(&mut m, &mut mem, 0x2002, FetchKind::Background);
    m.snoop_ppu_register(0x2001, 0x1E);
    assert_eq!(m.cpu_read(&mut mem, 0x5204), Some(0x40));
    m.snoop_ppu_register(0x2001, 0x00);
    assert_eq!(m.cpu_read(&mut mem, 0x5204), Some(0));
}

fn split_setup(ctrl: u8) -> (Mmc5, CartMemory) {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5104, 2);
    for i in 0..0x3C0u16 {
        w(&mut m, &mut mem, 0x5C00 + i, 0xA0 + (i % 32) as u8);
    }
    w(&mut m, &mut mem, 0x5C00 + 0x3C0, 0x1B);
    w(&mut m, &mut mem, 0x5104, 0);
    w(&mut m, &mut mem, 0x5200, ctrl);
    w(&mut m, &mut mem, 0x5202, 5);
    (m, mem)
}

#[test]
fn vertical_split_substitutes_tiles_on_the_configured_side() {
    // Left side, threshold 4: tiles 0-3 come from ExRAM.
    let (mut m, mut mem) = split_setup(0x80 | 4);
    mem.ciram.fill(0x77);
    lead_in(&mut m, &mut mem);
    let t2 = nt(&mut m, &mut mem, 0x2002, FetchKind::Background);
    assert_eq!(t2, 0xA2);
    assert_eq!(nt(&mut m, &mut mem, 0x23C0, FetchKind::Background), 0x1B);
    // Pattern from split bank 5 (4 KiB) -> 1 KiB banks 20...
    assert_eq!(pat(&mut m, &mut mem, 0x0000), 20);
    assert_eq!(pat(&mut m, &mut mem, 0x0C00), 23);
    let t3 = nt(&mut m, &mut mem, 0x2003, FetchKind::Background);
    assert_eq!(t3, 0xA3);
    let t4 = nt(&mut m, &mut mem, 0x2004, FetchKind::Background);
    assert_eq!(t4, 0x77, "outside the split region");
    // Right side: tiles >= 4 are substituted.
    let (mut m, mut mem) = split_setup(0xC0 | 4);
    mem.ciram.fill(0x77);
    lead_in(&mut m, &mut mem);
    assert_eq!(nt(&mut m, &mut mem, 0x2002, FetchKind::Background), 0x77);
    nt(&mut m, &mut mem, 0x23C0, FetchKind::Background);
    nt(&mut m, &mut mem, 0x2003, FetchKind::Background);
    assert_eq!(nt(&mut m, &mut mem, 0x2004, FetchKind::Background), 0xA4);
}

#[test]
fn vertical_split_uses_the_scroll_row() {
    let (mut m, mut mem) = split_setup(0x80 | 8);
    w(&mut m, &mut mem, 0x5201, 8);
    w(&mut m, &mut mem, 0x5104, 2);
    w(&mut m, &mut mem, 0x5C00 + 32 + 2, 0xEE);
    w(&mut m, &mut mem, 0x5104, 0);
    lead_in(&mut m, &mut mem);
    assert_eq!(nt(&mut m, &mut mem, 0x2002, FetchKind::Background), 0xEE);
    // Fine Y of the split row is applied to pattern fetches.
    assert_eq!(m.chr_read(&mut mem, 0x0000, FetchKind::Background), 20);
}
