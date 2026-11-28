//! Synthetic ROM builder for system tests.

/// Builds a ROM image of 0x400 bytes with `words` placed at the given byte offsets.
pub(super) fn make_rom(words: &[(usize, u32)]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x400];
    for &(off, w) in words {
        rom[off..off + 4].copy_from_slice(&w.to_le_bytes());
    }
    rom
}

/// Mode 3 + BG2, one red pixel at (0, 0), then loop.
pub(super) fn pixel_rom() -> Vec<u8> {
    make_rom(&[
        (0x00, 0xE3A0_0301), // mov r0, #0x04000000
        (0x04, 0xE3A0_1B01), // mov r1, #0x400
        (0x08, 0xE381_1003), // orr r1, r1, #3
        (0x0C, 0xE1C0_10B0), // strh r1, [r0]
        (0x10, 0xE3A0_2406), // mov r2, #0x06000000
        (0x14, 0xE3A0_301F), // mov r3, #0x1F
        (0x18, 0xE1C2_30B0), // strh r3, [r2]
        (0x1C, 0xEAFF_FFFE), // b .
    ])
}

/// Installs a VBlank handler through 0x03007FFC that counts IRQs at 0x02000000.
pub(super) fn irq_rom() -> Vec<u8> {
    make_rom(&[
        (0x00, 0xE3A0_0301), // mov r0, #0x04000000
        (0x04, 0xE59F_1024), // ldr r1, [pc, #0x24]  ; handler
        (0x08, 0xE59F_2024), // ldr r2, [pc, #0x24]  ; 0x03007FFC
        (0x0C, 0xE582_1000), // str r1, [r2]
        (0x10, 0xE3A0_3008), // mov r3, #8
        (0x14, 0xE1C0_30B4), // strh r3, [r0, #4]    ; DISPSTAT vblank irq
        (0x18, 0xE3A0_3001), // mov r3, #1
        (0x1C, 0xE280_4C02), // add r4, r0, #0x200
        (0x20, 0xE1C4_30B0), // strh r3, [r4]        ; IE
        (0x24, 0xE1C4_30B8), // strh r3, [r4, #8]    ; IME
        (0x28, 0xEAFF_FFFE), // b .
        (0x30, 0x0800_0040),
        (0x34, 0x0300_7FFC),
        (0x40, 0xE3A0_0301), // mov r0, #0x04000000
        (0x44, 0xE3A0_1001), // mov r1, #1
        (0x48, 0xE280_2C02), // add r2, r0, #0x200
        (0x4C, 0xE1C2_10B2), // strh r1, [r2, #2]    ; ack IF
        (0x50, 0xE3A0_3402), // mov r3, #0x02000000
        (0x54, 0xE593_4000), // ldr r4, [r3]
        (0x58, 0xE284_4001), // add r4, r4, #1
        (0x5C, 0xE583_4000), // str r4, [r3]
        (0x60, 0xE12F_FF1E), // bx lr
    ])
}

/// Calls SWI Div(7, 2) and stores r0/r1 at 0x02000000/4.
pub(super) fn div_rom() -> Vec<u8> {
    make_rom(&[
        (0x00, 0xE3A0_0007), // mov r0, #7
        (0x04, 0xE3A0_1002), // mov r1, #2
        (0x08, 0xEF06_0000), // swi 6
        (0x0C, 0xE3A0_3402), // mov r3, #0x02000000
        (0x10, 0xE583_0000), // str r0, [r3]
        (0x14, 0xE583_1004), // str r1, [r3, #4]
        (0x18, 0xEAFF_FFFE), // b .
    ])
}

/// Installs an acknowledging handler, enables the VBlank IRQ, then loops:
/// VBlankIntrWait; counter++ at 0x02000000.
pub(super) fn wait_rom() -> Vec<u8> {
    make_rom(&[
        (0x00, 0xE3A0_0301), // mov r0, #0x04000000
        (0x04, 0xE59F_104C), // ldr r1, [pc, #0x4C]  ; handler
        (0x08, 0xE59F_204C), // ldr r2, [pc, #0x4C]  ; 0x03007FFC
        (0x0C, 0xE582_1000), // str r1, [r2]
        (0x10, 0xE3A0_3008), // mov r3, #8
        (0x14, 0xE1C0_30B4), // strh r3, [r0, #4]
        (0x18, 0xE3A0_3001), // mov r3, #1
        (0x1C, 0xE280_4C02), // add r4, r0, #0x200
        (0x20, 0xE1C4_30B0), // strh r3, [r4]
        (0x24, 0xE1C4_30B8), // strh r3, [r4, #8]
        (0x28, 0xE3A0_5402), // mov r5, #0x02000000
        (0x2C, 0xEF05_0000), // swi 5
        (0x30, 0xE595_6000), // ldr r6, [r5]
        (0x34, 0xE286_6001), // add r6, r6, #1
        (0x38, 0xE585_6000), // str r6, [r5]
        (0x3C, 0xEAFF_FFFA), // b 0x2C
        (0x58, 0x0800_0060),
        (0x5C, 0x0300_7FFC),
        (0x60, 0xE3A0_0301), // mov r0, #0x04000000
        (0x64, 0xE3A0_1001), // mov r1, #1
        (0x68, 0xE280_2C02), // add r2, r0, #0x200
        (0x6C, 0xE1C2_10B2), // strh r1, [r2, #2]    ; ack IF
        (0x70, 0xE12F_FF1E), // bx lr
    ])
}
