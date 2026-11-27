//! MMC5 tests: set A/B selection for background fetches with 8x8 sprites
//! (the "Rom City Rampage" compatibility heuristic, not hardware behaviour).

use super::Mmc5;
use super::tests::{setup, w};
use crate::mapper::board::Board;
use crate::mapper::memory::CartMemory;
use crate::ppu::bus::FetchKind;

fn pat(m: &mut Mmc5, mem: &mut CartMemory, addr: u16, kind: FetchKind) -> u8 {
    m.notify_address(addr);
    m.chr_read(mem, addr, kind)
}

/// CHR mode 3 with A = 10..17; the B registers are left at power-on zero.
fn only_a() -> (Mmc5, CartMemory) {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5101, 3);
    for i in 0..8u16 {
        w(&mut m, &mut mem, 0x5120 + i, 10 + i as u8);
    }
    (m, mem)
}

/// Same as `only_a`, then B = 100..103 loaded, then A rewritten (last = A).
fn b_loaded_last_a() -> (Mmc5, CartMemory) {
    let (mut m, mut mem) = only_a();
    for i in 0..4u16 {
        w(&mut m, &mut mem, 0x5128 + i, 100 + i as u8);
    }
    w(&mut m, &mut mem, 0x5120, 10);
    (m, mem)
}

#[test]
fn b_registers_are_zero_at_power_on() {
    let (m, _mem) = setup();
    assert!(m.chr_b.iter().all(|&v| v == 0));
    assert!(!m.set_b_loaded());
}

#[test]
fn sprites_8x8_b_never_loaded_background_uses_current_rule() {
    let (mut m, mut mem) = only_a();
    assert_eq!(pat(&mut m, &mut mem, 0x0400, FetchKind::Background), 11);
    assert_eq!(pat(&mut m, &mut mem, 0x1400, FetchKind::Background), 15);
    // Writing a zero to a B register keeps B "not loaded"; last-write rule
    // then makes everything follow B (bank 0), as before.
    w(&mut m, &mut mem, 0x5128, 0);
    assert!(!m.set_b_loaded());
    assert_eq!(pat(&mut m, &mut mem, 0x0400, FetchKind::Background), 0);
    w(&mut m, &mut mem, 0x5121, 11);
    assert_eq!(pat(&mut m, &mut mem, 0x0400, FetchKind::Background), 11);
}

#[test]
fn sprites_8x8_b_loaded_background_uses_b_sprites_unchanged() {
    let (mut m, mut mem) = b_loaded_last_a();
    // Last write was A, yet the background reads B (mirrored to $1000).
    assert_eq!(pat(&mut m, &mut mem, 0x0400, FetchKind::Background), 101);
    assert_eq!(pat(&mut m, &mut mem, 0x1400, FetchKind::Background), 101);
    // Sprites and $2007 accesses still follow the last-written set (A).
    assert_eq!(pat(&mut m, &mut mem, 0x1400, FetchKind::Sprite), 15);
    assert_eq!(pat(&mut m, &mut mem, 0x0400, FetchKind::Cpu), 11);
    // After writing B last, sprites follow B as before.
    w(&mut m, &mut mem, 0x5129, 101);
    assert_eq!(pat(&mut m, &mut mem, 0x1400, FetchKind::Sprite), 101);
}

#[test]
fn sprites_8x8_any_single_nonzero_b_register_counts_as_loaded() {
    let (mut m, mut mem) = only_a();
    w(&mut m, &mut mem, 0x512B, 7);
    w(&mut m, &mut mem, 0x5120, 10);
    assert!(m.set_b_loaded());
    // Slot 0 maps to B register 0 (still zero): bank 0.
    assert_eq!(pat(&mut m, &mut mem, 0x0000, FetchKind::Background), 0);
    assert_eq!(pat(&mut m, &mut mem, 0x0C00, FetchKind::Background), 7);
}

#[test]
fn extended_attributes_background_is_unaffected() {
    let (mut m, mut mem) = b_loaded_last_a();
    w(&mut m, &mut mem, 0x5104, 2);
    w(&mut m, &mut mem, 0x5C07, 0b00_000011);
    w(&mut m, &mut mem, 0x5104, 1);
    m.notify_address(0x2007);
    let _ = m.nametable_read(&mut mem, 0x2007, FetchKind::Background);
    // ExRAM mode 1 selects 4 KiB bank 3 (1 KiB banks 12..15), not set B.
    assert_eq!(pat(&mut m, &mut mem, 0x0000, FetchKind::Background), 12);
    assert_eq!(pat(&mut m, &mut mem, 0x0C08, FetchKind::Background), 15);
}

#[test]
fn sprites_16_behaviour_is_unchanged() {
    for loaded in [false, true] {
        let (mut m, mut mem) = if loaded { b_loaded_last_a() } else { only_a() };
        m.snoop_ppu_register(0x2000, 0x20);
        // 8x16: background B, sprites A, CPU last written (A here).
        let want_bg = if loaded { 101 } else { 0 };
        assert_eq!(
            pat(&mut m, &mut mem, 0x0400, FetchKind::Background),
            want_bg
        );
        assert_eq!(pat(&mut m, &mut mem, 0x1400, FetchKind::Sprite), 15);
        assert_eq!(pat(&mut m, &mut mem, 0x0400, FetchKind::Cpu), 11);
    }
}
