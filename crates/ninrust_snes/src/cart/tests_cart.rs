//! Tests with synthetic ROM images.

use super::*;
use crate::cart::mapping::mirror;

const KIB: usize = 1024;

/// Deterministic filler byte for ROM offset `i`.
fn pat(i: usize) -> u8 {
    (i.wrapping_mul(7) ^ (i >> 8) ^ (i >> 16).wrapping_mul(13)) as u8
}

/// Builds a ROM of `size` bytes with a valid header at `hdr` (offset of the `$xxC0` block).
fn build(size: usize, hdr: usize, mode: u8, chip: u8, sram_code: u8, region: u8) -> Vec<u8> {
    let mut rom: Vec<u8> = (0..size).map(pat).collect();
    let h = &mut rom[hdr..hdr + 0x40];
    h[..0x15].copy_from_slice(b"SYNTHETIC TEST ROM   ");
    h[0x15] = mode;
    h[0x16] = chip;
    h[0x17] = 0x0A;
    h[0x18] = sram_code;
    h[0x19] = region;
    h[0x1C..0x1E].copy_from_slice(&0x1234u16.to_le_bytes());
    h[0x1E..0x20].copy_from_slice(&(!0x1234u16).to_le_bytes());
    h[0x3C..0x3E].copy_from_slice(&0x8000u16.to_le_bytes());
    rom
}

fn lorom(size: usize, chip: u8, sram: u8) -> Vec<u8> {
    build(size, 0x7FC0, 0x20, chip, sram, 1)
}

fn hirom(size: usize, chip: u8, sram: u8) -> Vec<u8> {
    build(size, 0xFFC0, 0x21, chip, sram, 1)
}

fn cart(rom: &[u8]) -> Cartridge {
    Cartridge::new(rom).expect("valid cartridge")
}

#[test]
fn detects_each_layout() {
    assert_eq!(cart(&lorom(512 * KIB, 0, 0)).header().layout, Layout::LoRom);
    assert_eq!(cart(&hirom(512 * KIB, 0, 0)).header().layout, Layout::HiRom);
    let ex = build(0x50_0000, 0x40FFC0, 0x25, 0, 0, 1);
    assert_eq!(cart(&ex).header().layout, Layout::ExHiRom);
}

#[test]
fn parses_header_fields() {
    let rom = build(512 * KIB, 0x7FC0, 0x30, 0x02, 3, 2);
    let c = cart(&rom);
    let h = c.header();
    assert_eq!(h.title, "SYNTHETIC TEST ROM");
    assert!(h.fast_rom);
    assert_eq!(h.chip, Chip::None);
    assert_eq!(h.rom_size, 512 * KIB);
    assert_eq!(h.sram_size, 8 * KIB);
    assert_eq!(h.region, 2);
    assert!(h.pal);
    assert!(!cart(&lorom(512 * KIB, 0, 0)).header().pal);
}

#[test]
fn copier_header_is_removed() {
    let rom = lorom(512 * KIB, 0, 0);
    let mut with = vec![0xAA; 512];
    with.extend_from_slice(&rom);
    let mut c = cart(&with);
    assert_eq!(c.header().rom_size, 512 * KIB);
    assert_eq!(c.read(0x00_8000), Some(pat(0)));
}

#[test]
fn rejects_bad_roms() {
    assert!(matches!(Cartridge::new(&[]), Err(CoreError::EmptyRom)));
    assert!(Cartridge::new(&vec![0u8; 64 * KIB]).is_err());
    assert!(Cartridge::new(&vec![0u8; 4 * KIB]).is_err());
}

#[test]
fn rejects_unsupported_coprocessors() {
    let msg = |chip: u8| match Cartridge::new(&lorom(512 * KIB, chip, 0)) {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(msg(0x13).contains("SuperFX"));
    assert!(msg(0x15).contains("SuperFX"));
    assert!(msg(0x34).contains("SA-1"));
    assert!(msg(0x43).contains("S-DD1"));
    assert!(msg(0xF3).contains("CX4"));
    assert!(msg(0x77).contains("Unknown"));
}

#[test]
fn lorom_mapping_and_mirrors() {
    let mut c = cart(&lorom(512 * KIB, 0, 0));
    assert_eq!(c.read(0x00_8000), Some(pat(0)));
    assert_eq!(c.read(0x80_FFFF), Some(pat(0x7FFF)));
    assert_eq!(c.read(0x01_8000), Some(pat(0x8000)));
    // $40:0000 mirrors ROM offset (0x40 * 0x8000) mod 512 KiB = 0.
    assert_eq!(c.read(0x40_0000), Some(pat(0)));
    assert_eq!(c.read(0x41_0005), Some(pat(0x8005)));
    assert_eq!(c.read(0x00_0000), None);
    assert_eq!(c.read(0x7E_8000), None);
}

#[test]
fn hirom_mapping() {
    let mut c = cart(&hirom(1024 * KIB, 0, 0));
    assert_eq!(c.read(0xC0_0000), Some(pat(0)));
    assert_eq!(c.read(0x00_8000), Some(pat(0x8000)));
    assert_eq!(c.read(0x01_8003), Some(pat(0x1_8003)));
    assert_eq!(c.read(0xC1_0010), Some(pat(0x1_0010)));
    assert_eq!(c.read(0x40_1234), Some(pat(0x1234)));
    assert_eq!(c.read(0x80_8000), Some(pat(0x8000)));
    assert_eq!(c.read(0x00_0000), None);
    assert_eq!(c.read(0x7F_0000), None);
}

#[test]
fn exhirom_mapping() {
    let mut c = cart(&build(0x60_0000, 0x40FFC0, 0x25, 0, 0, 1));
    assert_eq!(c.read(0xC0_0000), Some(pat(0)));
    assert_eq!(c.read(0xFF_FFFF), Some(pat(0x3F_FFFF)));
    assert_eq!(c.read(0x40_0000), Some(pat(0x40_0000)));
    assert_eq!(c.read(0x41_1234), Some(pat(0x41_1234)));
    assert_eq!(c.read(0x00_8000), Some(pat(0x40_8000)));
    assert_eq!(c.read(0x80_8000), Some(pat(0x8000)));
}

#[test]
fn non_power_of_two_sizes_mirror() {
    assert_eq!(mirror(0x18_0000, 0x18_0000), 0x10_0000);
    assert_eq!(mirror(0x1F_FFFF, 0x18_0000), 0x17_FFFF);
    assert_eq!(mirror(0x20_0000, 0x18_0000), 0x00_0000);
    assert_eq!(mirror(0x30_0000, 0x30_0000), 0x20_0000);
    // 1.5 MiB LoROM.
    let mut c = cart(&lorom(0x18_0000, 0, 0));
    assert_eq!(c.read(0x00_8000), Some(pat(0)));
    // Linear offset 0x18_0000 (bank $30) repeats the 512 KiB tail from 1 MiB.
    assert_eq!(c.read(0x30_8000), Some(pat(0x10_0000)));
    assert_eq!(c.read(0x3F_8000), Some(pat(0x10_0000 + 0x7_8000)));
    // 3 MiB LoROM: 2 MiB + 1 MiB tail repeated.
    let mut c = cart(&lorom(0x30_0000, 0, 0));
    assert_eq!(c.read(0x60_8000), Some(pat(0x20_0000)));
    assert_eq!(c.read(0x40_8000), Some(pat(0x20_0000)));
    assert_eq!(c.read(0x5F_8000), Some(pat(0x2F_8000)));
}

#[test]
fn lorom_sram() {
    let mut c = cart(&lorom(512 * KIB, 0, 3));
    assert_eq!(c.battery_ram().len(), 8 * KIB);
    c.write(0x70_0000, 0x5A);
    assert_eq!(c.read(0x70_0000), Some(0x5A));
    // 8 KiB mirrors every 0x2000.
    assert_eq!(c.read(0x70_2000), Some(0x5A));
    assert_eq!(c.read(0xF0_4000), Some(0x5A));
    assert_eq!(c.read(0x71_0000), Some(0x5A));
    assert_eq!(c.battery_ram()[0], 0x5A);
}

#[test]
fn hirom_sram() {
    let mut c = cart(&hirom(512 * KIB, 0, 3));
    c.write(0x20_6000, 0x11);
    c.write(0x30_7FFF, 0x22);
    assert_eq!(c.read(0x20_6000), Some(0x11));
    assert_eq!(c.read(0xA0_6000), Some(0x11));
    assert_eq!(c.read(0x30_7FFF), Some(0x22));
    assert_eq!(c.battery_ram()[0x1FFF], 0x22);
    assert_eq!(c.battery_ram()[0], 0x11);
}

#[test]
fn no_sram_is_unmapped() {
    let mut c = cart(&lorom(512 * KIB, 0, 0));
    c.write(0x70_0000, 1);
    assert_eq!(c.read(0x70_0000), None);
    assert!(c.battery_ram().is_empty());
    assert!(!c.take_dirty());
    let mut h = cart(&hirom(512 * KIB, 0, 0));
    assert_eq!(h.read(0x20_6000), None);
}

#[test]
fn dirty_flag_and_battery_load() {
    let mut c = cart(&lorom(512 * KIB, 0, 1));
    assert!(!c.take_dirty());
    c.write(0x70_0001, 9);
    assert!(c.take_dirty());
    assert!(!c.take_dirty());
    let saved = c.battery_ram().to_vec();
    let mut d = cart(&lorom(512 * KIB, 0, 1));
    d.load_battery_ram(&saved).expect("exact size");
    assert_eq!(d.read(0x70_0001), Some(9));
    assert!(!d.take_dirty());
    assert!(d.load_battery_ram(&[0; 3]).is_err());
}

fn state_bytes(c: &Cartridge) -> Vec<u8> {
    let mut w = StateWriter::new();
    c.save_state(&mut w);
    w.into_bytes()
}

fn dsp_check(rom: &[u8], dr: u32, sr: u32) {
    let mut c = cart(rom);
    assert!(c.read(sr).is_some());
    let before = state_bytes(&c);
    // 0x00 is the 16-bit multiply opcode, so the chip state changes.
    c.write(dr, 0x00);
    let after = state_bytes(&c);
    assert_ne!(before, after);
    // Writing the status register does nothing.
    c.write(sr, 0x99);
    assert_eq!(after, state_bytes(&c));
}

#[test]
fn dsp1_on_three_boards() {
    let small = lorom(1024 * KIB, 0x03, 0);
    assert_eq!(cart(&small).header().chip, Chip::Dsp1);
    dsp_check(&small, 0x30_8000, 0x30_C000);
    dsp_check(&small, 0xB0_BFFF, 0xBF_FFFF);
    let big = lorom(2048 * KIB, 0x05, 0);
    dsp_check(&big, 0x60_0000, 0x60_4000);
    dsp_check(&big, 0xEF_3FFF, 0xEF_7FFF);
    let hi = hirom(1024 * KIB, 0x03, 0);
    dsp_check(&hi, 0x00_6000, 0x00_7000);
    dsp_check(&hi, 0x9F_6FFF, 0x9F_7FFF);
    // ROM still reachable around the chip registers.
    let mut c = cart(&small);
    assert_eq!(c.read(0x00_8000), Some(pat(0)));
}

#[test]
fn state_round_trip() {
    let mut c = cart(&lorom(1024 * KIB, 0x04, 1));
    c.write(0x70_0000, 7);
    c.write(0x30_8000, 3);
    let bytes = state_bytes(&c);
    let mut d = cart(&lorom(1024 * KIB, 0x04, 1));
    d.load_state(&mut StateReader::new(&bytes)).expect("load");
    assert_eq!(d.read(0x70_0000), Some(7));
    assert!(d.take_dirty());
    let mut other = cart(&lorom(512 * KIB, 0, 1));
    assert!(other.load_state(&mut StateReader::new(&bytes)).is_err());
}
