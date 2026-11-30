//! Mapper registers through the 68000 bus and across save states.

use super::*;
use crate::m68k::bus::M68kBus;
use ninrust_core::state_format::decode_state;
use ninrust_core::{InputState, System, SystemKind, state_format::encode_state};

/// 5 MiB ROM: each 512 KiB page is filled with `0x40 + page`; code at 0x200 is `bra.s *`.
fn big_rom() -> Vec<u8> {
    let mut rom = vec![0u8; 10 << 19];
    for (p, chunk) in rom.chunks_mut(1 << 19).enumerate() {
        chunk.fill(0x40 + p as u8);
    }
    rom[0..4].copy_from_slice(&0x00FF_FFF0u32.to_be_bytes());
    rom[4..8].copy_from_slice(&0x200u32.to_be_bytes());
    rom[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    rom[0x190..0x193].copy_from_slice(b"J6 ");
    rom[0x1F0] = b'U';
    rom[0x1B0..0x1C0].fill(0x20);
    rom[0x200..0x202].copy_from_slice(&[0x60, 0xFE]);
    rom
}

#[test]
fn bus_register_writes_switch_banks() {
    let mut md = MegaDrive::from_bytes(&big_rom()).unwrap();
    assert_eq!(md.bus_mut().read8(0x08_1000), 0x41);
    md.bus_mut().write8(0xA1_30F3, 9); // byte write
    assert_eq!(md.bus_mut().read8(0x08_1000), 0x49);
    md.bus_mut().write16(0xA1_30F4, 0x0008); // word write lands on $A130F5
    assert_eq!(md.bus_mut().read8(0x10_1000), 0x48);
    assert_eq!(md.bus_mut().read8(0x01_0000), 0x40);
    // Reset rebuilds the cartridge: identity again.
    md.reset();
    assert_eq!(md.bus_mut().read8(0x08_1000), 0x41);
}

#[test]
fn state_version_3_round_trip_and_older_versions_load() {
    let mut md = MegaDrive::from_bytes(&big_rom()).unwrap();
    md.run_frame(&InputState::new());
    md.bus_mut().write8(0xA1_30F7, 9);
    let state = md.save_state();
    md.bus_mut().write8(0xA1_30F7, 3);
    md.load_state(&state).unwrap();
    assert_eq!(md.bus_mut().read8(0x18_0000), 0x49);

    // A version 2 state has no mapper block: it loads with identity registers.
    let (_, payload) = decode_state(&state, SystemKind::MegaDrive, md.rom_crc32()).unwrap();
    let old = encode_state(
        2,
        SystemKind::MegaDrive,
        md.rom_crc32(),
        &payload[..payload.len() - 12], // mapper block (11) + EEPROM flag (1)
    );
    md.bus_mut().write8(0xA1_30F7, 9);
    md.load_state(&old).unwrap();
    assert_eq!(md.bus_mut().read8(0x18_0000), 0x43);
}
