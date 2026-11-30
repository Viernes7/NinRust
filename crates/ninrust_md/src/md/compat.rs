//! ROM compatibility detection.

/// `btst #0,($A11100).l`: the Z80 bus-grant poll used by Sega's sound drivers.
const BUSACK_POLL: [u8; 8] = [0x08, 0x39, 0x00, 0x00, 0x00, 0xA1, 0x11, 0x00];

/// Detects the Nintendo DS "Sonic Classic Collection" ROMs.
///
/// Their emulator (jEnesisDS) runs every `$Axxx`/`$Fxxx` opcode as `$6xxx`, and the
/// ROMs were patched to rely on it: the `bne.s` that loops on the bus-grant poll
/// became a Line-A opcode (`$A6F6`). Real hardware (and a faithful 68000) would
/// take the Line-A exception there, so the CPU needs its compatibility mode.
/// A ROM qualifies when a `btst #0,($A11100).l` is followed by such an opcode.
pub(crate) fn needs_line_branch(rom: &[u8]) -> bool {
    let mut i = 0x200;
    while let Some(window) = rom.get(i..i + BUSACK_POLL.len() + 2) {
        if window[..BUSACK_POLL.len()] == BUSACK_POLL && matches!(window[8] >> 4, 0xA | 0xF) {
            return true;
        }
        i += 2;
    }
    false
}
