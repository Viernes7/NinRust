//! MMC5 tests: PRG, CHR, ExRAM, multiplier, state.

use ninrust_core::state_format::{StateReader, StateWriter};

use super::Mmc5;
use crate::mapper::board::{Board, MapperConfig};
use crate::mapper::memory::CartMemory;
use crate::mapper::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

pub(super) fn setup() -> (Mmc5, CartMemory) {
    let prg: Vec<u8> = (0..0x80000usize).map(|i| (i / 0x2000) as u8).collect();
    let chr: Vec<u8> = (0..0x40000usize).map(|i| (i / 0x400) as u8).collect();
    let config = MapperConfig {
        number: 5,
        submapper: 0,
        mirroring: Mirroring::Vertical,
        prg_rom_len: prg.len(),
        chr_len: chr.len(),
        chr_is_ram: false,
        prg_ram_len: 0x10000,
        battery: false,
    };
    (Mmc5::new(&config), CartMemory::new(&prg, &chr, 0, 0x10000))
}

pub(super) fn w(m: &mut Mmc5, mem: &mut CartMemory, addr: u16, v: u8) {
    m.cpu_write(mem, addr, v);
}

fn r(m: &mut Mmc5, mem: &mut CartMemory, addr: u16) -> Option<u8> {
    m.cpu_read(mem, addr)
}

fn windows(m: &mut Mmc5, mem: &mut CartMemory) -> [u8; 4] {
    [0x8000, 0xA000, 0xC000, 0xE000].map(|a| r(m, mem, a).unwrap_or(0xEE))
}

#[test]
fn prg_mode_0_maps_one_32k_window() {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5100, 0);
    w(&mut m, &mut mem, 0x5117, 0x8B);
    assert_eq!(windows(&mut m, &mut mem), [8, 9, 10, 11]);
}

#[test]
fn prg_mode_1_maps_two_16k_windows() {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5100, 1);
    w(&mut m, &mut mem, 0x5115, 0x85);
    w(&mut m, &mut mem, 0x5117, 0x87);
    assert_eq!(windows(&mut m, &mut mem), [4, 5, 6, 7]);
}

#[test]
fn prg_mode_2_maps_16k_8k_8k() {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5100, 2);
    w(&mut m, &mut mem, 0x5115, 0x82);
    w(&mut m, &mut mem, 0x5116, 0x90);
    w(&mut m, &mut mem, 0x5117, 0x91);
    assert_eq!(windows(&mut m, &mut mem), [2, 3, 0x10, 0x11]);
}

#[test]
fn prg_mode_3_maps_four_8k_windows_and_boots_at_last_bank() {
    let (mut m, mut mem) = setup();
    assert_eq!(r(&mut m, &mut mem, 0xE000), Some(0x7F % 64));
    for (i, a) in [0x5114u16, 0x5115, 0x5116, 0x5117].iter().enumerate() {
        w(&mut m, &mut mem, *a, 0x80 | (i as u8 + 20));
    }
    assert_eq!(windows(&mut m, &mut mem), [20, 21, 22, 23]);
}

#[test]
fn prg_ram_rom_bit_and_write_protect() {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5113, 2);
    w(&mut m, &mut mem, 0x6000, 0x55);
    assert_eq!(r(&mut m, &mut mem, 0x6000), Some(0), "protected");
    w(&mut m, &mut mem, 0x5102, 2);
    w(&mut m, &mut mem, 0x5103, 1);
    w(&mut m, &mut mem, 0x6000, 0x55);
    assert_eq!(r(&mut m, &mut mem, 0x6000), Some(0x55));
    assert_eq!(mem.prg_ram.get(0x4000).copied(), Some(0x55));
    // RAM in an $8000 window (bit 7 clear), ROM when set.
    w(&mut m, &mut mem, 0x5114, 3);
    w(&mut m, &mut mem, 0x8000, 0x66);
    assert_eq!(r(&mut m, &mut mem, 0x8000), Some(0x66));
    w(&mut m, &mut mem, 0x5114, 0x83);
    w(&mut m, &mut mem, 0x8000, 0x77);
    assert_eq!(r(&mut m, &mut mem, 0x8000), Some(3));
    // $E000 is always ROM.
    w(&mut m, &mut mem, 0x5117, 0x01);
    assert_eq!(r(&mut m, &mut mem, 0xE000), Some(1));
}

fn pattern(m: &mut Mmc5, mem: &mut CartMemory, addr: u16, kind: FetchKind) -> u8 {
    m.notify_address(addr);
    m.chr_read(mem, addr, kind)
}

#[test]
fn chr_modes_map_expected_windows() {
    let (mut m, mut mem) = setup();
    let cases = [
        (0u8, 5u8, 5u16 * 8),
        (1, 5, 5 * 4),
        (2, 5, 5 * 2),
        (3, 5, 5),
    ];
    for (mode, reg, base) in cases {
        w(&mut m, &mut mem, 0x5101, mode);
        for a in 0x5120..=0x5127 {
            w(&mut m, &mut mem, a, reg);
        }
        let got = pattern(&mut m, &mut mem, 0x0000, FetchKind::Cpu);
        assert_eq!(u16::from(got), base, "mode {mode} slot 0");
    }
    w(&mut m, &mut mem, 0x5101, 0);
    w(&mut m, &mut mem, 0x5127, 2);
    assert_eq!(pattern(&mut m, &mut mem, 0x1C00, FetchKind::Cpu), 23);
    w(&mut m, &mut mem, 0x5101, 1);
    w(&mut m, &mut mem, 0x5123, 1);
    assert_eq!(pattern(&mut m, &mut mem, 0x0800, FetchKind::Cpu), 6);
}

/// Sets A = 10..17 and B = 100..103 in CHR mode 3; the last write is B.
fn both_sets() -> (Mmc5, CartMemory) {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5101, 3);
    for i in 0..8u16 {
        w(&mut m, &mut mem, 0x5120 + i, 10 + i as u8);
    }
    for i in 0..4u16 {
        w(&mut m, &mut mem, 0x5128 + i, 100 + i as u8);
    }
    (m, mem)
}

#[test]
fn chr_sprites_8x8_last_write_a_uses_a_for_sprites_and_cpu() {
    // Background fetches are covered by `tests_chr` (Rom City Rampage rule).
    let (mut m, mut mem) = both_sets();
    w(&mut m, &mut mem, 0x5120, 10);
    assert_eq!(pattern(&mut m, &mut mem, 0x1400, FetchKind::Sprite), 15);
    assert_eq!(pattern(&mut m, &mut mem, 0x0400, FetchKind::Cpu), 11);
}

#[test]
fn chr_sprites_8x8_last_write_b_uses_b_everywhere() {
    // FCEUX-like compatibility rule (see `uses_set_b`), not hardware.
    let (mut m, mut mem) = both_sets();
    assert_eq!(
        pattern(&mut m, &mut mem, 0x0400, FetchKind::Background),
        101
    );
    assert_eq!(
        pattern(&mut m, &mut mem, 0x1400, FetchKind::Background),
        101
    );
    assert_eq!(pattern(&mut m, &mut mem, 0x1400, FetchKind::Sprite), 101);
    assert_eq!(pattern(&mut m, &mut mem, 0x0800, FetchKind::Cpu), 102);
    // Writing A again switches sprites back to A; the background stays on
    // B because B has been loaded (see `tests_chr`).
    w(&mut m, &mut mem, 0x5122, 50);
    assert_eq!(
        pattern(&mut m, &mut mem, 0x0800, FetchKind::Background),
        102
    );
    assert_eq!(pattern(&mut m, &mut mem, 0x0800, FetchKind::Sprite), 50);
}

#[test]
fn chr_sprites_16_keep_hardware_set_selection() {
    for last_b in [true, false] {
        let (mut m, mut mem) = both_sets();
        if !last_b {
            w(&mut m, &mut mem, 0x5120, 40);
        }
        m.snoop_ppu_register(0x2000, 0x20);
        // Background always B (mirrored to $1000), sprites always A.
        assert_eq!(
            pattern(&mut m, &mut mem, 0x0400, FetchKind::Background),
            101
        );
        assert_eq!(
            pattern(&mut m, &mut mem, 0x1400, FetchKind::Background),
            101
        );
        assert_eq!(pattern(&mut m, &mut mem, 0x1400, FetchKind::Sprite), 15);
        // CPU accesses use the set written last.
        let (addr, want) = if last_b { (0x0800, 102) } else { (0x0000, 40) };
        assert_eq!(pattern(&mut m, &mut mem, addr, FetchKind::Cpu), want);
    }
}

#[test]
fn chr_upper_bits_apply_to_following_writes() {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5101, 3);
    w(&mut m, &mut mem, 0x5130, 0);
    w(&mut m, &mut mem, 0x5120, 0x05);
    w(&mut m, &mut mem, 0x5130, 1);
    w(&mut m, &mut mem, 0x5121, 0x05);
    // Bank 0x105 wraps over 256 banks of 1 KiB.
    assert_eq!(pattern(&mut m, &mut mem, 0x0000, FetchKind::Cpu), 5);
    assert_eq!(pattern(&mut m, &mut mem, 0x0400, FetchKind::Cpu), 5);
    w(&mut m, &mut mem, 0x5123, 0x00);
    assert_eq!(m.chr_a.get(3).copied(), Some(0x100));
}

#[test]
fn exram_cpu_access_follows_mode() {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5104, 2);
    w(&mut m, &mut mem, 0x5C10, 0x42);
    assert_eq!(r(&mut m, &mut mem, 0x5C10), Some(0x42));
    w(&mut m, &mut mem, 0x5104, 3);
    w(&mut m, &mut mem, 0x5C10, 0x99);
    assert_eq!(r(&mut m, &mut mem, 0x5C10), Some(0x42));
    w(&mut m, &mut mem, 0x5104, 0);
    assert_eq!(r(&mut m, &mut mem, 0x5C10), None);
    w(&mut m, &mut mem, 0x5C10, 0x99);
    w(&mut m, &mut mem, 0x5104, 2);
    assert_eq!(r(&mut m, &mut mem, 0x5C10), Some(0), "idle write stores 0");
}

#[test]
fn multiplier_returns_the_unsigned_product() {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5205, 200);
    w(&mut m, &mut mem, 0x5206, 100);
    assert_eq!(r(&mut m, &mut mem, 0x5205), Some((20000u16 & 0xFF) as u8));
    assert_eq!(r(&mut m, &mut mem, 0x5206), Some((20000u16 >> 8) as u8));
}

#[test]
fn audio_registers_are_ignored() {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5000, 0xFF);
    w(&mut m, &mut mem, 0x5011, 0x12);
    assert_eq!(r(&mut m, &mut mem, 0x5010), Some(0));
    assert_eq!(r(&mut m, &mut mem, 0x5015), Some(0));
    assert_eq!(r(&mut m, &mut mem, 0x5000), None);
}

#[test]
fn state_round_trip_preserves_registers() {
    let (mut m, mut mem) = setup();
    w(&mut m, &mut mem, 0x5100, 1);
    w(&mut m, &mut mem, 0x5104, 2);
    w(&mut m, &mut mem, 0x5C20, 0x77);
    w(&mut m, &mut mem, 0x5105, 0xE4);
    w(&mut m, &mut mem, 0x5130, 2);
    w(&mut m, &mut mem, 0x5129, 9);
    w(&mut m, &mut mem, 0x5203, 30);
    w(&mut m, &mut mem, 0x5204, 0x80);
    let mut wr = StateWriter::new();
    m.save_state(&mut wr);
    let bytes = wr.into_bytes();
    let (mut other, _) = setup();
    let mut rd = StateReader::new(&bytes);
    other.load_state(&mut rd).expect("valid state");
    assert!(rd.is_finished());
    let mut wr2 = StateWriter::new();
    other.save_state(&mut wr2);
    assert_eq!(bytes, wr2.into_bytes());
    assert_eq!(other.cpu_read(&mut mem, 0x5C20), Some(0x77));
    assert!(other.irq_enabled && other.nt_map == 0xE4);
    let mut short = StateReader::new(&bytes[..10]);
    assert!(other.load_state(&mut short).is_err());
}
