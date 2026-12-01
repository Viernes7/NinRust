use super::header::parse;
use super::test_support::ines;
use crate::mapper::Mirroring;
use ninrust_core::error::CoreError;

#[test]
fn nrom_128_header() {
    let h = parse(&ines(0, 1, 1, 1)).expect("valid");
    assert_eq!(
        (h.prg_rom_len, h.chr_rom_len, h.chr_ram_len),
        (0x4000, 0x2000, 0)
    );
    assert_eq!(h.mirroring, Mirroring::Vertical);
    assert_eq!(h.prg_ram_len, 0x2000);
    assert!(!h.nes2);
}

#[test]
fn nrom_256_header_uses_chr_ram_when_no_chr_rom() {
    let h = parse(&ines(0, 2, 0, 0)).expect("valid");
    assert_eq!(h.prg_rom_len, 0x8000);
    assert_eq!(h.chr_ram_len, 0x2000);
    assert_eq!(h.mirroring, Mirroring::Horizontal);
}

#[test]
fn wrong_signature_is_rejected() {
    let mut rom = ines(0, 1, 1, 0);
    rom[0] = b'X';
    assert!(matches!(parse(&rom), Err(CoreError::InvalidHeader(_))));
}

#[test]
fn short_input_is_too_small() {
    assert!(matches!(
        parse(&[0x4E, 0x45]),
        Err(CoreError::RomTooSmall { .. })
    ));
}

#[test]
fn truncated_prg_is_too_small_without_panic() {
    let mut rom = ines(0, 2, 1, 0);
    rom.truncate(16 + 0x4000);
    assert!(matches!(parse(&rom), Err(CoreError::RomTooSmall { .. })));
}

#[test]
fn zero_prg_is_invalid() {
    assert!(matches!(
        parse(&ines(0, 0, 1, 0)),
        Err(CoreError::InvalidHeader(_))
    ));
}

#[test]
fn nes2_mapper_submapper_and_ram_shifts() {
    let mut rom = ines(1, 1, 1, 0x02);
    rom[7] = 0x08 | 0x10;
    rom[8] = 0x32; // mapper bits 8-11 = 2, submapper 3
    rom[10] = 0x71; // 128 B volatile + 8 KiB battery
    rom[11] = 0x07; // 8 KiB CHR RAM
    let h = parse(&rom).expect("valid");
    assert!(h.nes2 && h.battery);
    assert_eq!(h.mapper, 0x211);
    assert_eq!(h.submapper, 3);
    assert_eq!(h.prg_ram_len, 128 + 8192);
    assert_eq!(h.chr_ram_len, 8192);
}

#[test]
fn nes2_zero_prg_ram_falls_back_for_mmc1() {
    let mut rom = ines(1, 1, 1, 0);
    rom[7] = 0x08;
    assert_eq!(parse(&rom).expect("valid").prg_ram_len, 0x2000);
}

#[test]
fn nes2_exponent_notation_and_overflow() {
    let mut rom = ines(0, 1, 0, 0);
    rom[7] = 0x08;
    rom[9] = 0x0F;
    rom[4] = (14 << 2) | 1; // 2^14 * 3 = 48 KiB
    rom.resize(16 + 48 * 1024, 0);
    assert_eq!(parse(&rom).expect("valid").prg_rom_len, 48 * 1024);
    rom[4] = 0xFF;
    assert!(parse(&rom).is_err());
}

#[test]
fn diskdude_junk_ignores_byte_7() {
    let mut rom = ines(1, 1, 1, 0);
    rom[7] = 0x40;
    rom[12..16].copy_from_slice(b"Disk");
    assert_eq!(parse(&rom).expect("valid").mapper, 1);
    rom[12..16].fill(0);
    assert_eq!(parse(&rom).expect("valid").mapper, 0x41);
}

#[test]
fn four_screen_bit_wins() {
    let h = parse(&ines(0, 1, 1, 0x09)).expect("valid");
    assert_eq!(h.mirroring, Mirroring::FourScreen);
}

#[test]
fn byte_15_four_score_is_read_only_in_nes2() {
    let mut rom = ines(0, 1, 1, 0);
    rom[7] = 0x08;
    rom[15] = 0x02;
    let h = parse(&rom).expect("valid");
    assert_eq!(h.expansion_device, Some(2));
    assert!(h.declares_four_score());
    rom[7] = 0;
    let h = parse(&rom).expect("valid");
    assert_eq!(h.expansion_device, None);
    assert!(!h.declares_four_score());
}
