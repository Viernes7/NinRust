//! EEPROM cartridges through the 68000 bus and across save states (version 3).

use super::*;
use crate::m68k::bus::M68kBus;
use ninrust_core::state_format::{decode_state, encode_state};
use ninrust_core::{System, SystemKind};

/// 512 KiB ROM with product code MK-1215 (X24C01) and code `bra.s *` at 0x200.
fn eeprom_rom() -> Vec<u8> {
    let mut rom = vec![0u8; 0x8_0000];
    rom[0..4].copy_from_slice(&0x00FF_FFF0u32.to_be_bytes());
    rom[4..8].copy_from_slice(&0x200u32.to_be_bytes());
    rom[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    rom[0x180..0x18E].copy_from_slice(b"GM MK-1215 -00");
    rom[0x190..0x193].copy_from_slice(b"J6 ");
    rom[0x1F0] = b'U';
    rom[0x1B0..0x1B2].copy_from_slice(b"RA");
    rom[0x1B2] = 0xE8;
    rom[0x1B4..0x1B8].copy_from_slice(&0x20_0001u32.to_be_bytes());
    rom[0x1B8..0x1BC].copy_from_slice(&0x20_0001u32.to_be_bytes());
    rom[0x200..0x202].copy_from_slice(&[0x60, 0xFE]);
    rom
}

fn pins(md: &mut MegaDrive, sda: bool, scl: bool) {
    md.bus_mut()
        .write8(0x20_0001, u8::from(sda) | u8::from(scl) << 1);
}

fn clock_byte(md: &mut MegaDrive, byte: u8) {
    for i in (0..8).rev() {
        let b = byte >> i & 1 != 0;
        pins(md, b, false);
        pins(md, b, true);
        pins(md, b, false);
    }
    pins(md, true, false);
    pins(md, true, true);
    pins(md, true, false);
}

fn write_cell(md: &mut MegaDrive, addr: u8, value: u8) {
    pins(md, true, false);
    pins(md, true, true);
    pins(md, false, true);
    pins(md, false, false);
    clock_byte(md, addr << 1);
    clock_byte(md, value);
    pins(md, false, false);
    pins(md, false, true);
    pins(md, true, true);
}

#[test]
fn idle_line_reads_high_and_save_is_exposed() {
    let mut md = MegaDrive::from_bytes(&eeprom_rom()).unwrap();
    assert_eq!(md.bus_mut().read8(0x20_0001) & 1, 1);
    assert_eq!(md.battery_ram().map(<[u8]>::len), Some(128));
    write_cell(&mut md, 3, 0x5D);
    assert_eq!(md.battery_ram().map(|d| d[3]), Some(0x5D));
    assert!(md.take_battery_dirty());
    // Reset keeps the chip contents (frontend battery path).
    md.reset();
    assert_eq!(md.battery_ram().map(|d| d[3]), Some(0x5D));
}

#[test]
fn state_v3_round_trip_and_v2_loads_with_fresh_eeprom() {
    let mut md = MegaDrive::from_bytes(&eeprom_rom()).unwrap();
    write_cell(&mut md, 7, 0x21);
    let state = md.save_state();
    write_cell(&mut md, 7, 0x22);
    md.load_state(&state).unwrap();
    assert_eq!(md.battery_ram().map(|d| d[7]), Some(0x21));

    // Version 2 payload: no mapper block (11 bytes) and no EEPROM block.
    let (_, payload) = decode_state(&state, SystemKind::MegaDrive, md.rom_crc32()).unwrap();
    let eeprom_len = 1 + 4 + 128 + 3 + 4 + 2 + 2;
    let cut = payload.len() - eeprom_len - 11;
    let old = encode_state(2, SystemKind::MegaDrive, md.rom_crc32(), &payload[..cut]);
    md.load_state(&old).unwrap();
    assert_eq!(md.battery_ram().map(|d| d[7]), Some(0xFF));
}
