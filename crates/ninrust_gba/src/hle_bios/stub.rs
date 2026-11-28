//! Hand-assembled BIOS stub image (16 KiB). No Nintendo code is used.
//!
//! Vectors: 0x00 reset, 0x04 undefined, 0x08 SWI, 0x0C/0x10 aborts, 0x14 reserved,
//! 0x18 IRQ, 0x1C FIQ. IRQ handler at 0x80, SWI stub at 0x100 (VBlankIntrWait) and
//! 0x108 (IntrWait). The system calls `enter_exception(Swi)` and then sets pc to
//! [`stub_entry`]`(n)` for SWI 4 and 5 only.

/// Entry of VBlankIntrWait (sets r0 = 1, r1 = 1 and falls into IntrWait).
pub const VBLANK_INTR_WAIT_ENTRY: u32 = 0x100;
/// Entry of IntrWait (r0 = discard old flags, r1 = interrupt mask).
pub const INTR_WAIT_ENTRY: u32 = 0x108;
/// Address of the IRQ handler.
pub const IRQ_HANDLER: u32 = 0x80;

/// True when SWI `n` must run as ARM code from the stub.
pub fn swi_needs_stub(n: u8) -> bool {
    n == 0x04 || n == 0x05
}

/// Stub entry address for SWI `n`, if it needs the stub.
pub fn stub_entry(n: u8) -> Option<u32> {
    match n {
        0x04 => Some(INTR_WAIT_ENTRY),
        0x05 => Some(VBLANK_INTR_WAIT_ENTRY),
        _ => None,
    }
}

/// (address, word, assembly)
pub const LISTING: &[(u32, u32, &str)] = &[
    (0x00, 0xE3A0_F302, "mov pc, #0x08000000"),
    (0x04, 0xE1B0_F00E, "movs pc, lr"),
    (0x08, 0xEA00_003C, "b 0x100"),
    (0x0C, 0xE25E_F004, "subs pc, lr, #4"),
    (0x10, 0xE25E_F004, "subs pc, lr, #4"),
    (0x14, 0x0000_0000, "andeq r0, r0, r0 (reserved)"),
    (0x18, 0xEA00_0018, "b 0x80"),
    (0x1C, 0xE25E_F004, "subs pc, lr, #4"),
    // IRQ handler
    (0x80, 0xE92D_500F, "stmfd sp!, {r0-r3, r12, lr}"),
    (0x84, 0xE3A0_0301, "mov r0, #0x04000000"),
    (0x88, 0xE28F_E000, "add lr, pc, #0"),
    (0x8C, 0xE510_F004, "ldr pc, [r0, #-4]"),
    (0x90, 0xE8BD_500F, "ldmfd sp!, {r0-r3, r12, lr}"),
    (0x94, 0xE25E_F004, "subs pc, lr, #4"),
    // VBlankIntrWait
    (0x100, 0xE3A0_0001, "mov r0, #1"),
    (0x104, 0xE3A0_1001, "mov r1, #1"),
    // IntrWait
    (0x108, 0xE92D_401C, "stmfd sp!, {r2, r3, r4, lr}"),
    (0x10C, 0xE14F_4000, "mrs r4, spsr"),
    (0x110, 0xE3A0_3301, "mov r3, #0x04000000"),
    (0x114, 0xE350_0000, "cmp r0, #0"),
    (0x118, 0x1153_20B8, "ldrhne r2, [r3, #-8]"),
    (0x11C, 0x11C2_2001, "bicne r2, r2, r1"),
    (0x120, 0x1143_20B8, "strhne r2, [r3, #-8]"),
    (0x124, 0xE3A0_2001, "mov r2, #1"),
    (0x128, 0xE5C3_2208, "strb r2, [r3, #0x208]"),
    (0x12C, 0xE321_F01F, "msr cpsr_c, #0x1F"),
    // loop
    (0x130, 0xE153_20B8, "ldrh r2, [r3, #-8]"),
    (0x134, 0xE012_2001, "ands r2, r2, r1"),
    (0x138, 0x1A00_0002, "bne 0x148"),
    (0x13C, 0xE3A0_2000, "mov r2, #0"),
    (0x140, 0xE5C3_2301, "strb r2, [r3, #0x301]"),
    (0x144, 0xEAFF_FFF9, "b 0x130"),
    // done
    (0x148, 0xE321_F09F, "msr cpsr_c, #0x9F"),
    (0x14C, 0xE153_20B8, "ldrh r2, [r3, #-8]"),
    (0x150, 0xE1C2_2001, "bic r2, r2, r1"),
    (0x154, 0xE143_20B8, "strh r2, [r3, #-8]"),
    (0x158, 0xE321_F0D3, "msr cpsr_c, #0xD3"),
    (0x15C, 0xE169_F004, "msr spsr_fc, r4"),
    (0x160, 0xE8BD_401C, "ldmfd sp!, {r2, r3, r4, lr}"),
    (0x164, 0xE1B0_F00E, "movs pc, lr"),
];

/// Build the 16 KiB BIOS image (unlisted words are zero).
pub fn bios_image() -> Box<[u8; 0x4000]> {
    let mut img = Box::new([0u8; 0x4000]);
    for &(addr, word, _) in LISTING {
        let a = addr as usize;
        img[a..a + 4].copy_from_slice(&word.to_le_bytes());
    }
    img
}
