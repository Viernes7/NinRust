//! MMC3 unit tests.

use super::*;

fn setup(mirroring: Mirroring) -> (Mmc3, CartMemory) {
    let prg: Vec<u8> = (0..16u8).flat_map(|b| vec![b; 0x2000]).collect();
    let chr: Vec<u8> = (0..=255u8).flat_map(|b| vec![b; 0x400]).collect();
    let cfg = MapperConfig {
        number: 4,
        submapper: 0,
        mirroring,
        prg_rom_len: prg.len(),
        chr_len: chr.len(),
        chr_is_ram: false,
        prg_ram_len: 0x2000,
        battery: false,
    };
    (Mmc3::new(&cfg), CartMemory::new(&prg, &chr, 0, 0x2000))
}

fn reg(m: &mut Mmc3, mem: &mut CartMemory, select: u8, r: u8, v: u8) {
    m.cpu_write(mem, 0x8000, select | r);
    m.cpu_write(mem, 0x8001, v);
}

fn rd(m: &mut Mmc3, mem: &mut CartMemory, a: u16) -> u8 {
    m.cpu_read(mem, a).unwrap()
}

fn rise(m: &mut Mmc3) {
    m.notify_address(0x0000);
    for _ in 0..4 {
        m.cpu_cycle();
    }
    m.notify_address(0x1000);
}

#[test]
fn prg_modes_map_the_right_banks() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    reg(&mut m, &mut mem, 0, 6, 3);
    reg(&mut m, &mut mem, 0, 7, 4);
    assert_eq!(
        [0x8000, 0xA000, 0xC000, 0xE000].map(|a| rd(&mut m, &mut mem, a)),
        [3, 4, 14, 15]
    );
    reg(&mut m, &mut mem, 0x40, 6, 3);
    assert_eq!(
        [0x8000, 0xA000, 0xC000, 0xE000].map(|a| rd(&mut m, &mut mem, a)),
        [14, 4, 3, 15]
    );
}

#[test]
fn chr_inversion_and_r0_r1_ignore_bit_0() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    reg(&mut m, &mut mem, 0, 0, 0x11);
    reg(&mut m, &mut mem, 0, 1, 0x23);
    reg(&mut m, &mut mem, 0, 2, 0x30);
    reg(&mut m, &mut mem, 0, 5, 0x35);
    let mut c = |m: &mut Mmc3, addrs: [u16; 4]| {
        addrs.map(|a| m.chr_read(&mut mem, a, FetchKind::Background))
    };
    assert_eq!(
        c(&mut m, [0, 0x400, 0x800, 0xC00]),
        [0x10, 0x11, 0x22, 0x23]
    );
    assert_eq!(c(&mut m, [0x1000, 0x1C00, 0, 0]), [0x30, 0x35, 0x10, 0x10]);
    m.select = 0x80;
    assert_eq!(
        c(&mut m, [0x1000, 0x1400, 0, 0x1C00]),
        [0x10, 0x11, 0x30, 0x23]
    );
}

#[test]
fn mirroring_write_and_four_screen_override() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    m.cpu_write(&mut mem, 0xA000, 1);
    assert_eq!(m.mirroring(), Mirroring::Horizontal);
    m.cpu_write(&mut mem, 0xA000, 0);
    assert_eq!(m.mirroring(), Mirroring::Vertical);
    let (mut f, mut mem) = setup(Mirroring::FourScreen);
    f.cpu_write(&mut mem, 0xA000, 1);
    assert_eq!(f.mirroring(), Mirroring::FourScreen);
}

#[test]
fn prg_ram_write_protect_and_disable() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    m.cpu_write(&mut mem, 0x6000, 5);
    assert_eq!(m.cpu_read(&mut mem, 0x6000), Some(5));
    m.cpu_write(&mut mem, 0xA001, 0xC0);
    m.cpu_write(&mut mem, 0x6000, 9);
    assert_eq!(m.cpu_read(&mut mem, 0x6000), Some(5));
    m.cpu_write(&mut mem, 0xA001, 0x00);
    assert_eq!(m.cpu_read(&mut mem, 0x6000), None);
}

#[test]
fn irq_fires_after_latch_plus_one_rises_and_acknowledges() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    m.cpu_write(&mut mem, 0xC000, 3);
    m.cpu_write(&mut mem, 0xC001, 0);
    m.cpu_write(&mut mem, 0xE001, 0);
    for _ in 0..3 {
        rise(&mut m);
        assert!(!m.irq_pending());
    }
    rise(&mut m);
    assert!(m.irq_pending());
    m.cpu_write(&mut mem, 0xE000, 0);
    assert!(!m.irq_pending());
}

#[test]
fn close_a12_rises_are_filtered() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    m.cpu_write(&mut mem, 0xC000, 0);
    m.cpu_write(&mut mem, 0xE001, 0);
    rise(&mut m);
    assert!(m.irq_pending());
    m.cpu_write(&mut mem, 0xE000, 0);
    m.cpu_write(&mut mem, 0xE001, 0);
    m.notify_address(0x0000);
    m.cpu_cycle();
    m.cpu_cycle();
    m.notify_address(0x1000);
    assert!(!m.irq_pending());
}

#[test]
fn a12_must_stay_low_for_four_cycle_boundaries() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    m.cpu_write(&mut mem, 0xC000, 0);
    m.cpu_write(&mut mem, 0xE001, 0);
    // A 9-dot gap contains exactly 3 cycle boundaries: filtered.
    m.notify_address(0x0000);
    for _ in 0..3 {
        m.cpu_cycle();
    }
    m.notify_address(0x1000);
    assert!(!m.irq_pending());
    // Staying low through a fourth boundary clocks the counter.
    m.notify_address(0x0000);
    for _ in 0..4 {
        m.cpu_cycle();
    }
    m.notify_address(0x1000);
    assert!(m.irq_pending());
}

#[test]
fn c001_sets_reload_flag() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    m.cpu_write(&mut mem, 0xC000, 5);
    m.cpu_write(&mut mem, 0xE001, 0);
    rise(&mut m);
    rise(&mut m);
    m.cpu_write(&mut mem, 0xC001, 0);
    for _ in 0..5 {
        rise(&mut m);
        assert!(!m.irq_pending());
    }
    rise(&mut m);
    assert!(m.irq_pending());
}

#[test]
fn state_round_trip() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    reg(&mut m, &mut mem, 0x40, 6, 7);
    m.cpu_write(&mut mem, 0xA000, 1);
    m.cpu_write(&mut mem, 0xC000, 2);
    m.cpu_write(&mut mem, 0xE001, 0);
    rise(&mut m);
    let mut w = StateWriter::new();
    m.save_state(&mut w);
    let bytes = w.into_bytes();
    let (mut n, _) = setup(Mirroring::Vertical);
    n.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(n.mirroring(), Mirroring::Horizontal);
    assert_eq!(rd(&mut n, &mut mem, 0xC000), 7);
    rise(&mut n);
    rise(&mut n);
    assert_eq!(n.irq_pending(), {
        rise(&mut m);
        rise(&mut m);
        m.irq_pending()
    });
}

fn armed_irq(m: &mut Mmc3, mem: &mut CartMemory) {
    m.cpu_write(mem, 0xC000, 1);
    m.cpu_write(mem, 0xC001, 0);
    m.cpu_write(mem, 0xE001, 0);
}

/// Advances `n` M2 cycles with the A12 level currently on the bus.
fn idle(m: &mut Mmc3, n: u8) {
    for _ in 0..n {
        m.cpu_cycle();
    }
}

#[test]
fn sprite_phase_clocks_once_with_mixed_pattern_tables() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    armed_irq(&mut m, &mut mem);
    // Background phase at $0000.
    m.notify_fetch(0x0000, FetchKind::Background);
    idle(&mut m, 8);
    // Sprite phase: $1000 sprite, ~20 dots low ($0000 mask sprites), $1000.
    m.notify_fetch(0x1000, FetchKind::Sprite); // reload: counter = 1
    assert!(!m.irq_pending());
    m.notify_fetch(0x0FC0, FetchKind::Sprite);
    idle(&mut m, 7);
    m.notify_fetch(0x1FF0, FetchKind::Sprite); // second rise: ignored
    assert!(!m.irq_pending());
    // Next line: background accesses re-arm the sprite phase.
    m.notify_fetch(0x0000, FetchKind::Background);
    idle(&mut m, 8);
    m.notify_fetch(0x1000, FetchKind::Sprite); // counter 1 -> 0: IRQ
    assert!(m.irq_pending());
}

#[test]
fn sprite_rise_counts_again_without_background_access() {
    // Control for the test above: with CPU-kind accesses (no filtering by
    // phase) both rises clock the counter.
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    armed_irq(&mut m, &mut mem);
    m.notify_fetch(0x0000, FetchKind::Background);
    idle(&mut m, 8);
    m.notify_fetch(0x1000, FetchKind::Cpu);
    m.notify_fetch(0x0000, FetchKind::Cpu);
    idle(&mut m, 8);
    m.notify_fetch(0x1000, FetchKind::Cpu);
    assert!(m.irq_pending());
}

#[test]
fn background_phase_rises_clock_every_line() {
    // Background at $1000, sprites at $0000: one rise per line from the
    // background fetches, none from sprites.
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    armed_irq(&mut m, &mut mem);
    for line in 0..2 {
        m.notify_fetch(0x0000, FetchKind::Sprite);
        idle(&mut m, 8);
        // One rise per line: reload on line 0, 1 -> 0 on line 1.
        m.notify_fetch(0x1000, FetchKind::Background);
        m.notify_fetch(0x1008, FetchKind::Background);
        assert_eq!(m.irq_pending(), line == 1);
    }
}

#[test]
fn cpu_access_rearms_sprite_phase() {
    let (mut m, mut mem) = setup(Mirroring::Vertical);
    armed_irq(&mut m, &mut mem);
    m.notify_fetch(0x0000, FetchKind::Sprite);
    idle(&mut m, 8);
    m.notify_fetch(0x1000, FetchKind::Sprite); // clocks (reload)
    m.notify_address(0x0000); // $2006-style CPU access
    idle(&mut m, 8);
    m.notify_fetch(0x1000, FetchKind::Sprite); // clocks again: 1 -> 0
    assert!(m.irq_pending());
}
