//! Helpers shared by the cartridge tests.

/// Builds an iNES 1.0 image. PRG bank `n` (16 KiB) is filled with `n`,
/// CHR 1 KiB block `n` with `0x80 + n`.
pub fn ines(mapper: u8, prg_banks: u8, chr_banks: u8, flags6: u8) -> Vec<u8> {
    let mut rom = vec![0u8; 16];
    rom[..4].copy_from_slice(b"NES\x1A");
    rom[4] = prg_banks;
    rom[5] = chr_banks;
    rom[6] = (mapper << 4) | (flags6 & 0x0F);
    rom[7] = mapper & 0xF0;
    for bank in 0..prg_banks {
        rom.extend(std::iter::repeat_n(bank, 0x4000));
    }
    for block in 0..usize::from(chr_banks) * 8 {
        rom.extend(std::iter::repeat_n(0x80u8.wrapping_add(block as u8), 0x400));
    }
    rom
}
