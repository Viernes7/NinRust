//! Tests for the Sega bank mapper (ROMs over 4 MiB).

use super::*;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Builds a ROM of `pages` 512 KiB pages whose bytes identify their page.
fn paged_rom(pages: usize, product: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; pages << 19];
    for (p, chunk) in r.chunks_mut(1 << 19).enumerate() {
        chunk.fill(p as u8 + 0x40);
    }
    r[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    r[0x180..0x180 + product.len()].copy_from_slice(product);
    r
}

/// Page number seen at the start of the 512 KiB window `n`.
fn seen(c: &Cartridge, n: u32) -> u8 {
    c.read8((n << 19) + 0x1234) - 0x40
}

fn write_reg(c: &mut Cartridge, n: u32, value: u8) {
    c.write_mapper_register(0xA1_30F1 + n * 2, value);
}

#[test]
fn large_rom_accepted_and_identity_after_reset() {
    let c = Cartridge::new(&paged_rom(10, b"GM T-99999-00 ")).unwrap();
    assert!(c.mapper().is_some());
    for n in 1..8u32 {
        assert_eq!(seen(&c, n), n as u8, "window {n}");
    }
}

#[test]
fn rom_over_limit_rejected() {
    let mut rom = paged_rom(20, b"GM T-99999-00 ");
    assert!(Cartridge::new(&rom).is_ok());
    rom.push(0);
    assert!(Cartridge::new(&rom).is_err());
}

#[test]
fn register_writes_switch_banks_and_bank0_is_fixed() {
    let mut c = Cartridge::new(&paged_rom(10, b"GM T-99999-00 ")).unwrap();
    write_reg(&mut c, 1, 9);
    write_reg(&mut c, 7, 8);
    write_reg(&mut c, 4, 0);
    assert_eq!(seen(&c, 1), 9);
    assert_eq!(seen(&c, 7), 8);
    assert_eq!(seen(&c, 4), 0);
    assert_eq!(seen(&c, 2), 2);
    // Window 0 never moves, and an even address does not hit a register.
    assert_eq!(seen(&c, 0), 0);
    c.write_mapper_register(0xA1_30F2, 5);
    c.write_mapper_register(0xA1_30F1, 5);
    assert_eq!(seen(&c, 0), 0);
    assert_eq!(seen(&c, 1), 9);
    // Reading the first bytes of window 1 keeps the offset inside the page.
    assert_eq!(c.read8(0x08_0000 + 0x7_FFFF), 0x40 + 9);
}

#[test]
fn pages_past_the_rom_mirror_with_the_power_of_two_mask() {
    let mut c = Cartridge::new(&paged_rom(10, b"GM T-99999-00 ")).unwrap();
    // 5 MiB padded to 8 MiB: page 16 is not addressable (6 bits keep 0..=63), page 8 is.
    write_reg(&mut c, 2, 8);
    assert_eq!(seen(&c, 2), 8);
    // Page 10 is past the 10 pages of data: padding (0xFF).
    write_reg(&mut c, 2, 10);
    assert_eq!(c.read8(0x10_0000), 0xFF);
    // Page 16 wraps to page 0 of the 8 MiB mask.
    write_reg(&mut c, 2, 16);
    assert_eq!(seen(&c, 2), 0);
}

#[test]
fn small_rom_unaffected() {
    let rom = paged_rom(4, b"GM T-99999-00 ");
    let mut c = Cartridge::new(&rom).unwrap();
    assert!(c.mapper().is_none());
    write_reg(&mut c, 1, 3);
    for n in 0..4 {
        assert_eq!(seen(&c, n), n as u8);
    }
    // 2 MiB ROM mirrors with the plain mask.
    let c = Cartridge::new(&paged_rom(2, b"GM T-99999-00 ")).unwrap();
    assert_eq!(seen(&c, 4), 0);
    assert_eq!(seen(&c, 5), 1);
}

#[test]
fn known_product_code_enables_mapper() {
    let c = Cartridge::new(&paged_rom(4, b"GM MK-12056-00")).unwrap();
    assert!(c.mapper().is_some());
    let c = Cartridge::new(&paged_rom(4, b"GM T-12056  -00")).unwrap();
    assert!(c.mapper().is_some());
}

#[test]
fn sram_wins_over_the_mapper_bank() {
    let mut rom = paged_rom(10, b"GM T-99999-00 ");
    rom[0x1B0..0x1B2].copy_from_slice(b"RA");
    rom[0x1B2] = 0xF8;
    rom[0x1B4..0x1B8].copy_from_slice(&0x20_0001u32.to_be_bytes());
    rom[0x1B8..0x1BC].copy_from_slice(&0x20_03FFu32.to_be_bytes());
    let mut c = Cartridge::new(&rom).unwrap();
    write_reg(&mut c, 4, 6);
    assert_eq!(c.read8(0x20_0001), 0x40 + 6);
    c.write_sram_control(1);
    c.write8(0x20_0001, 0x5A);
    assert_eq!(c.read8(0x20_0001), 0x5A);
    // Outside the SRAM span the bank still shows.
    assert_eq!(c.read8(0x20_1000), 0x40 + 6);
    c.write_sram_control(0);
    assert_eq!(c.read8(0x20_0001), 0x40 + 6);
}

#[test]
fn mapper_state_round_trip() {
    let rom = paged_rom(10, b"GM T-99999-00 ");
    let mut c = Cartridge::new(&rom).unwrap();
    write_reg(&mut c, 3, 9);
    let mut w = StateWriter::new();
    c.save_mapper_state(&mut w);
    let bytes = w.into_bytes();
    let mut d = Cartridge::new(&rom).unwrap();
    d.load_mapper_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(seen(&d, 3), 9);
    // A cartridge without a mapper accepts and ignores the registers.
    let mut flat = Cartridge::new(&paged_rom(4, b"GM T-99999-00 ")).unwrap();
    flat.load_mapper_state(&mut StateReader::new(&bytes))
        .unwrap();
    assert_eq!(seen(&flat, 3), 3);
}
