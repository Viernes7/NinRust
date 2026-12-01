//! Synthetic LoROM images for the system tests.

/// Address of the NMI handler in the synthetic ROM.
const NMI_AT: usize = 0x100;
/// Address of the IRQ handler in the synthetic ROM.
const IRQ_AT: usize = 0x140;

/// Builds a 32 KiB LoROM with `main` at `$8000`, an NMI handler that does
/// `INC $10` and an IRQ handler that reads `$4211` and does `INC $11`.
pub fn lorom(main: &[u8], region: u8, sram_kib: u8) -> Vec<u8> {
    let mut rom = vec![0xEAu8; 0x8000];
    rom[..main.len()].copy_from_slice(main);
    // NMI: INC $10 ; RTI
    rom[NMI_AT..NMI_AT + 3].copy_from_slice(&[0xE6, 0x10, 0x40]);
    // IRQ: LDA $4211 ; INC $11 ; RTI
    rom[IRQ_AT..IRQ_AT + 6].copy_from_slice(&[0xAD, 0x11, 0x42, 0xE6, 0x11, 0x40]);
    let h = &mut rom[0x7FC0..0x8000];
    h[..0x15].copy_from_slice(b"SYNTHETIC TEST ROM   ");
    h[0x15] = 0x20;
    h[0x16] = if sram_kib > 0 { 0x02 } else { 0x00 };
    h[0x17] = 0x05;
    h[0x18] = sram_kib;
    h[0x19] = region;
    h[0x1C..0x1E].copy_from_slice(&0x1234u16.to_le_bytes());
    h[0x1E..0x20].copy_from_slice(&(!0x1234u16).to_le_bytes());
    let nmi = 0x8000u16 + NMI_AT as u16;
    let irq = 0x8000u16 + IRQ_AT as u16;
    h[0x3A..0x3C].copy_from_slice(&nmi.to_le_bytes());
    h[0x3C..0x3E].copy_from_slice(&0x8000u16.to_le_bytes());
    h[0x3E..0x40].copy_from_slice(&irq.to_le_bytes());
    rom
}

/// Main program: enable NMI, set CGRAM colour 0 to pure red, turn the screen
/// on and idle with `WAI`.
pub fn red_screen_program() -> Vec<u8> {
    vec![
        0x78, // SEI
        0x9C, 0x21, 0x21, // STZ $2121
        0xA9, 0x1F, 0x8D, 0x22, 0x21, // LDA #$1F ; STA $2122
        0xA9, 0x00, 0x8D, 0x22, 0x21, // LDA #$00 ; STA $2122
        0xA9, 0x80, 0x8D, 0x00, 0x42, // LDA #$80 ; STA $4200 (NMI on)
        0xA9, 0x0F, 0x8D, 0x00, 0x21, // LDA #$0F ; STA $2100 (screen on)
        0xCB, // WAI
        0x80, 0xFD, // BRA -3
    ]
}

/// Main program: V-IRQ at line 100, then idle with `WAI`.
pub fn virq_program() -> Vec<u8> {
    vec![
        0xA9, 0x64, 0x8D, 0x09, 0x42, // LDA #100 ; STA $4209
        0x9C, 0x0A, 0x42, // STZ $420A
        0xA9, 0x20, 0x8D, 0x00, 0x42, // LDA #$20 ; STA $4200 (V IRQ)
        0x58, // CLI
        0xCB, // WAI
        0x80, 0xFD, // BRA -3
    ]
}

/// Main program: write `$55` to SRAM (`$70:0000`) and idle.
pub fn sram_program() -> Vec<u8> {
    vec![
        0xA9, 0x55, 0x8F, 0x00, 0x00, 0x70, // LDA #$55 ; STA $700000
        0xCB, // WAI
        0x80, 0xFD, // BRA -3
    ]
}
