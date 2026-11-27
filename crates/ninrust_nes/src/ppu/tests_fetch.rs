//! Fetch sequence of rendered lines and A12 behavior.

use super::Ppu;
use super::bus::FetchKind;
use super::test_bus::{TestBus, run_dots, run_to};
use crate::cartridge::Cartridge;

fn line_reads(ctrl: u8) -> Vec<(u16, FetchKind)> {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    ppu.oam.fill(0xFF);
    ppu.cpu_write(0x2000, ctrl, &mut bus);
    ppu.cpu_write(0x2001, 0x18, &mut bus);
    run_to(&mut ppu, &mut bus, 10, 0);
    bus.reads.clear();
    run_dots(&mut ppu, &mut bus, 341);
    bus.reads
}

#[test]
fn visible_line_fetch_sequence_is_complete() {
    let reads = line_reads(0);
    assert_eq!(reads.len(), 34 * 4 + 2 + 32);
    let bg = reads
        .iter()
        .filter(|r| r.1 == FetchKind::Background)
        .count();
    let sp = reads.iter().filter(|r| r.1 == FetchKind::Sprite).count();
    assert_eq!((bg, sp), (34 * 4 + 2, 32));
    for tile in 0..34 {
        let base = if tile < 32 { tile * 4 } else { tile * 4 + 32 };
        let (nt, at) = (reads[base].0, reads[base + 1].0);
        assert!((0x2000..0x2400).contains(&nt) || (0x2400..0x3000).contains(&nt));
        assert_eq!(at & 0x3C0, 0x3C0);
        assert!(reads[base + 2].0 < 0x2000);
        assert_eq!(reads[base + 3].0, reads[base + 2].0 + 8);
        assert!(
            reads[base..base + 4]
                .iter()
                .all(|r| r.1 == FetchKind::Background)
        );
    }
    assert_eq!(reads[168].0, reads[169].0);
    assert!(reads[128..160].iter().all(|r| r.1 == FetchKind::Sprite));
}

#[test]
fn pattern_fetches_honour_the_ppuctrl_tables() {
    let reads = line_reads(0x10);
    assert!(reads[2].0 >= 0x1000 && reads[2].0 < 0x2000);
    assert!(reads[128 + 2].0 < 0x1000);
    let reads = line_reads(0x08);
    assert!(reads[2].0 < 0x1000);
    for slot in 0..8 {
        let addr = reads[128 + slot * 4 + 2].0;
        assert_eq!(addr, 0x1000 | 0x0FF0);
    }
}

#[test]
fn tall_sprite_slots_without_sprites_fetch_tile_ff_from_table_1000() {
    let reads = line_reads(0x20);
    assert_eq!(reads[128 + 2].0 & 0x1FF0, 0x1FE0);
}

/// Tracks the A12 line dot by dot, like the MMC3 M2 filter: a rise counts as
/// filtered only if A12 was low for at least 9 dots (3 CPU cycles) before it.
#[derive(Default)]
struct A12Tracker {
    high: bool,
    low_dots: u32,
    raw: usize,
    filtered: usize,
}

impl A12Tracker {
    /// Feeds the addresses read during one dot (possibly none).
    fn dot(&mut self, addrs: &[u16]) {
        for addr in addrs {
            let high = addr & 0x1000 != 0;
            if high && !self.high {
                self.raw += 1;
                self.filtered += usize::from(self.low_dots >= 9);
            }
            if high {
                self.low_dots = 0;
            }
            self.high = high;
        }
        if !self.high {
            self.low_dots += 1;
        }
    }
}

/// Runs lines 20..24 with sprites at $1000 and background at $0000 and
/// returns the (raw, filtered) rise counts of each of the 4 measured lines.
fn a12_rises_per_line() -> Vec<(usize, usize)> {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    ppu.cpu_write(0x2000, 0x08, &mut bus);
    ppu.cpu_write(0x2001, 0x18, &mut bus);
    run_to(&mut ppu, &mut bus, 10, 0);
    let mut tracker = A12Tracker::default();
    let mut lines = Vec::new();
    for line in 0..14 {
        let (raw, filtered) = (tracker.raw, tracker.filtered);
        for _ in 0..341 {
            let seen = bus.reads.len();
            ppu.tick(&mut bus);
            let addrs: Vec<u16> = bus.reads[seen..].iter().map(|r| r.0).collect();
            tracker.dot(&addrs);
        }
        // The first lines only warm the tracker up.
        if line >= 10 {
            lines.push((tracker.raw - raw, tracker.filtered - filtered));
        }
    }
    lines
}

#[test]
fn raw_a12_rises_once_per_sprite_slot() {
    for (raw, _) in a12_rises_per_line() {
        assert!(raw >= 8, "raw rises: {raw}");
    }
}

#[test]
fn mmc3_filtered_a12_rises_once_per_rendered_line() {
    for (_, filtered) in a12_rises_per_line() {
        assert_eq!(filtered, 1);
    }
}

/// Mapper 4 image: 2 x 16 KiB PRG, 1 x 8 KiB CHR.
fn mmc3_rom() -> Vec<u8> {
    let mut rom = vec![0u8; 16];
    rom[..4].copy_from_slice(b"NES");
    rom[4] = 2;
    rom[5] = 1;
    rom[6] = 0x40;
    rom.extend(std::iter::repeat_n(0u8, 0x8000 + 0x2000));
    rom
}

#[test]
fn real_mmc3_counts_one_clock_per_rendered_line() {
    let Ok(mut cart) = Cartridge::new(&mmc3_rom()) else {
        panic!("mmc3 test cartridge must load");
    };
    cart.cpu_write(0xC000, 3);
    cart.cpu_write(0xC001, 0);
    cart.cpu_write(0xE001, 0);
    let mut ppu = Ppu::new();
    ppu.cpu_write(0x2000, 0x08, &mut cart);
    let mut dots = 0u32;
    let mut tick = |ppu: &mut Ppu, cart: &mut Cartridge| {
        ppu.tick(cart);
        dots += 1;
        if dots % 3 == 0 {
            cart.cpu_cycle();
        }
    };
    while ppu.scanline() != 20 || ppu.dot() != 0 {
        tick(&mut ppu, &mut cart);
    }
    ppu.cpu_write(0x2001, 0x18, &mut cart);
    // One clock per line near dot 260: line 20 reloads (3), lines 21-22 count
    // 2 and 1, line 23 reaches zero and asserts the IRQ.
    for line in 20..23 {
        while ppu.scanline() != line || ppu.dot() != 300 {
            tick(&mut ppu, &mut cart);
        }
        assert!(!cart.irq_pending(), "early IRQ on line {line}");
    }
    while ppu.scanline() != 23 || ppu.dot() != 250 {
        tick(&mut ppu, &mut cart);
    }
    assert!(!cart.irq_pending());
    while ppu.scanline() != 23 || ppu.dot() != 300 {
        tick(&mut ppu, &mut cart);
    }
    assert!(cart.irq_pending());
}

#[test]
fn real_mmc3_with_background_at_1000_counts_one_clock_per_line() {
    let Ok(mut cart) = Cartridge::new(&mmc3_rom()) else {
        panic!("mmc3 test cartridge must load");
    };
    cart.cpu_write(0xC000, 3);
    cart.cpu_write(0xC001, 0);
    cart.cpu_write(0xE001, 0);
    let mut ppu = Ppu::new();
    // Background at $1000, sprites at $0000: A12 rises at dot 325 of each
    // line. The 9-dot low gap before dot 5 of the next line (garbage nametable
    // fetches) is shorter than the MMC3 filter and must not clock again.
    ppu.cpu_write(0x2000, 0x10, &mut cart);
    let mut dots = 0u32;
    let mut tick = |ppu: &mut Ppu, cart: &mut Cartridge| {
        ppu.tick(cart);
        dots += 1;
        if dots % 3 == 0 {
            cart.cpu_cycle();
        }
    };
    while ppu.scanline() != 20 || ppu.dot() != 0 {
        tick(&mut ppu, &mut cart);
    }
    ppu.cpu_write(0x2001, 0x18, &mut cart);
    // Line 20 dot 5 reloads (3); dot 325 of lines 20, 21 and 22 count 2, 1, 0.
    while ppu.scanline() != 22 || ppu.dot() != 300 {
        tick(&mut ppu, &mut cart);
    }
    assert!(!cart.irq_pending());
    while ppu.scanline() != 23 || ppu.dot() != 0 {
        tick(&mut ppu, &mut cart);
    }
    assert!(cart.irq_pending());
}

#[test]
fn no_fetches_in_vblank_or_when_rendering_is_disabled() {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    run_to(&mut ppu, &mut bus, 20, 0);
    run_dots(&mut ppu, &mut bus, 341);
    assert!(bus.reads.is_empty());
    ppu.cpu_write(0x2001, 0x18, &mut bus);
    run_to(&mut ppu, &mut bus, 241, 0);
    bus.reads.clear();
    run_to(&mut ppu, &mut bus, 261, 0);
    assert!(bus.reads.is_empty());
}
