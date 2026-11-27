use super::*;
use crate::cpu::bus::CpuBus;
use crate::region::Region;
use ninrust_core::{Button, StateWriter};

/// NROM-128 image: 16 KiB PRG (filled with 0xEA), 8 KiB CHR.
fn ines(prg_patch: &[(usize, u8)]) -> Vec<u8> {
    let mut rom = vec![0u8; 16];
    rom[..4].copy_from_slice(b"NES\x1A");
    rom[4] = 1;
    rom[5] = 1;
    let mut prg = vec![0xEAu8; 0x4000];
    for (i, b) in prg_patch {
        prg[*i] = *b;
    }
    rom.extend(prg);
    rom.extend(vec![0u8; 0x2000]);
    rom
}

fn bus() -> Bus {
    let cart = Cartridge::new(&ines(&[(0, 0x42), (0x3FFC, 0x00), (0x3FFD, 0x80)])).unwrap();
    Bus::new(cart, 48_000)
}

#[test]
fn ram_mirrors() {
    let mut b = bus();
    b.write(0x0001, 0x55);
    assert_eq!(b.read(0x0801), 0x55);
    assert_eq!(b.read(0x1801), 0x55);
    b.write(0x1FFF, 0x77);
    assert_eq!(b.peek(0x07FF), 0x77);
}

#[test]
fn prg_mirrors_and_cycles_count() {
    let mut b = bus();
    assert_eq!(b.read(0x8000), 0x42);
    assert_eq!(b.read(0xC000), 0x42);
    assert_eq!(b.cycles(), 2);
    assert_eq!(b.ppu().dot(), 6);
}

#[test]
fn open_bus_behaviour() {
    let mut b = bus();
    assert_eq!(b.read(0x8000), 0x42);
    // Unmapped $4018 returns the last value on the bus.
    assert_eq!(b.read(0x4018), 0x42);
    // $5000 is not served by NROM either.
    assert_eq!(b.read(0x5000), 0x42);
    // Controller reads keep the upper bits of the bus (0x42 & 0xE0 = 0x40).
    assert_eq!(b.read(0x4016), 0x40);
}

#[test]
fn ppu_registers_mirror() {
    let mut b = bus();
    b.write(0x2000, 0x80);
    b.write(0x2008, 0x00);
    assert_eq!(b.read(0x2002) & 0x80, 0);
    // $3FFA mirrors $2002.
    b.write(0x2001, 0x00);
    let _ = b.read(0x3FFA);
}

#[test]
fn joypad_reads_through_4016() {
    let mut b = bus();
    let mut input = InputState::new();
    input.press(0, Button::A);
    input.press(0, Button::Select);
    input.press(1, Button::B);
    b.set_input(&input);
    b.write(0x4016, 1);
    b.write(0x4016, 0);
    let p1: Vec<u8> = (0..8).map(|_| b.read(0x4016) & 1).collect();
    let p2: Vec<u8> = (0..8).map(|_| b.read(0x4017) & 1).collect();
    assert_eq!(p1, [1, 0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(p2, [0, 1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(b.read(0x4016) & 1, 1);
}

#[test]
fn oam_dma_takes_513_or_514_cycles() {
    // The halt cycle is followed by an alignment cycle when the write cycle
    // had an even index (the APU phase the hardware aligns to).
    let mut b = bus();
    let start = b.cycles();
    b.write(0x4014, 0x00);
    assert_eq!(b.cycles() - start, 515, "write(1) + halt + align + 512");
    let mut b = bus();
    b.read(0x8000);
    let start = b.cycles();
    b.write(0x4014, 0x00);
    assert_eq!(b.cycles() - start, 514, "write(1) + halt + 512");
}

/// Reads until the APU frame IRQ flag rises; returns the number of reads.
fn reads_until_frame_irq(b: &mut Bus) -> u32 {
    for n in 1..40_000 {
        b.read(0x8000);
        if b.apu().irq_line() {
            return n;
        }
    }
    0
}

#[test]
fn apu_irq_reaches_the_cpu_one_cycle_after_the_flag() {
    let mut b = bus();
    b.write(0x4017, 0);
    assert!(reads_until_frame_irq(&mut b) > 0);
    assert!(!b.cur.irq, "not visible to the polling in the same cycle");
    b.read(0x8000);
    assert!(b.cur.irq);
    b.read(0x8000);
    assert!(b.interrupts().irq);
}

#[test]
fn irq_raised_during_oam_dma_is_not_seen_by_the_sta_poll() {
    let mut probe = bus();
    probe.write(0x4017, 0);
    let n = reads_until_frame_irq(&mut probe);
    assert!(n > 20);
    let mut b = bus();
    b.write(0x4017, 0);
    for _ in 0..n - 10 {
        b.read(0x8000);
    }
    b.write(0x4014, 0x00);
    assert!(b.apu().irq_line(), "the flag rose during the DMA");
    assert!(!b.interrupts().irq, "the STA poll predates the DMA");
    b.read(0x8000);
    assert!(b.interrupts().irq, "the next instruction polls it");
}

#[test]
fn oam_dma_copies_page() {
    let mut b = bus();
    for i in 0..256u16 {
        b.write(0x0200 + i, i as u8);
    }
    b.write(0x2003, 0);
    b.write(0x4014, 0x02);
    b.write(0x2003, 5);
    assert_eq!(b.read(0x2004), 5);
}

fn run_until_nmi(b: &mut Bus, limit: u32) -> u32 {
    for n in 0..limit {
        b.read(0x8000);
        if b.interrupts().nmi {
            return n;
        }
    }
    limit
}

#[test]
fn nmi_edge_and_acknowledge() {
    let mut b = bus();
    b.write(0x2000, 0x80);
    let n = run_until_nmi(&mut b, 40_000);
    assert!(n < 40_000, "NMI never raised");
    b.acknowledge_nmi();
    assert!(!b.interrupts().nmi);
    b.read(0x8000);
    assert!(!b.interrupts().nmi, "no new edge while the line stays high");
    // Toggling the enable bit while VBlank is set creates a new edge.
    b.write(0x2000, 0x00);
    b.write(0x2000, 0x80);
    b.read(0x8000);
    b.read(0x8000);
    assert!(b.interrupts().nmi);
}

#[test]
fn lines_lag_one_cycle() {
    let mut b = bus();
    b.write(0x2000, 0x80);
    let mut prev_seen = false;
    for _ in 0..40_000 {
        b.read(0x8000);
        let latch = b.cur.nmi;
        // `interrupts()` reports the state before the most recent cycle.
        assert_eq!(b.interrupts().nmi, prev_seen);
        prev_seen = latch;
        if latch {
            break;
        }
    }
    assert!(prev_seen);
}

#[test]
fn state_round_trip() {
    let mut b = bus();
    b.write(0x0010, 9);
    b.write(0x2000, 0x80);
    for _ in 0..500 {
        b.read(0x8000);
    }
    let mut w = StateWriter::new();
    b.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut c = bus();
    assert!(
        c.load_state(&mut ninrust_core::StateReader::new(&bytes))
            .is_ok()
    );
    assert_eq!(c.cycles(), b.cycles());
    assert_eq!(c.peek(0x0010), 9);
    assert_eq!(c.ppu().dot(), b.ppu().dot());
}

fn pal_bus() -> Bus {
    let cart = Cartridge::new(&ines(&[(0, 0x42), (0x3FFC, 0x00), (0x3FFD, 0x80)])).unwrap();
    Bus::with_region(cart, 48_000, Region::Pal)
}

fn dots_total(b: &Bus) -> u64 {
    let ppu = b.ppu();
    u64::from(ppu.scanline()) * 341 + u64::from(ppu.dot())
}

#[test]
fn pal_runs_exactly_16_dots_per_5_cycles() {
    let mut b = pal_bus();
    let mut pattern = Vec::new();
    for _ in 0..20 {
        let before = dots_total(&b);
        b.read(0x8000);
        pattern.push(dots_total(&b) - before);
    }
    assert_eq!(pattern.iter().sum::<u64>(), 64);
    for chunk in pattern.chunks(5) {
        assert_eq!(chunk, [3, 3, 3, 3, 4]);
    }
}

#[test]
fn pal_writes_and_reads_share_the_pattern() {
    let mut b = pal_bus();
    for _ in 0..5 {
        b.write(0x0000, 1);
    }
    assert_eq!(dots_total(&b), 16);
    for _ in 0..5 {
        b.read(0x0000);
    }
    assert_eq!(dots_total(&b), 32);
    assert_eq!(b.cycles(), 10);
}

#[test]
fn ntsc_cycle_is_always_three_dots() {
    let mut b = bus();
    for i in 1..=50u64 {
        b.read(0x8000);
        assert_eq!(dots_total(&b), 3 * i);
    }
}

#[test]
fn pal_state_trailer_roundtrips_dot_phase() {
    let mut b = pal_bus();
    for _ in 0..7 {
        b.read(0x8000);
    }
    let mut w = StateWriter::new();
    b.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut copy = pal_bus();
    copy.load_state(&mut ninrust_core::StateReader::new(&bytes))
        .unwrap();
    for _ in 0..13 {
        b.read(0x8000);
        copy.read(0x8000);
    }
    assert_eq!(dots_total(&b), dots_total(&copy));
}

#[test]
fn ntsc_state_has_no_trailer_and_loads_into_pal() {
    let mut b = bus();
    for _ in 0..10 {
        b.read(0x8000);
    }
    let mut w = StateWriter::new();
    b.save_state(&mut w);
    let ntsc_bytes = w.into_bytes();
    let mut p = pal_bus();
    for _ in 0..3 {
        p.read(0x8000);
    }
    let mut w = StateWriter::new();
    p.save_state(&mut w);
    assert_eq!(
        w.into_bytes().len(),
        ntsc_bytes.len() + 2,
        "PAL adds a 2-byte trailer"
    );
    let mut target = pal_bus();
    target
        .load_state(&mut ninrust_core::StateReader::new(&ntsc_bytes))
        .unwrap();
    assert_eq!(target.region(), Region::Pal);
}
