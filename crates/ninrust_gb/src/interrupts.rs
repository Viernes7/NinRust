//! Interrupt sources, register addresses and dispatch vectors.

/// Interrupt flag register (IF) address.
pub const IF_ADDR: u16 = 0xFF0F;
/// Interrupt enable register (IE) address.
pub const IE_ADDR: u16 = 0xFFFF;

/// V-blank interrupt bit (highest priority).
pub const VBLANK: u8 = 0x01;
/// LCD STAT interrupt bit.
pub const STAT: u8 = 0x02;
/// Timer overflow interrupt bit.
pub const TIMER: u8 = 0x04;
/// Serial transfer complete interrupt bit.
pub const SERIAL: u8 = 0x08;
/// Joypad interrupt bit (lowest priority).
pub const JOYPAD: u8 = 0x10;
/// Mask of the five implemented interrupt bits.
pub const ALL: u8 = 0x1F;

/// Returns the dispatch vector for a single interrupt bit, or `None` if `bit`
/// is not exactly one implemented interrupt.
pub fn vector(bit: u8) -> Option<u16> {
    match bit {
        VBLANK => Some(0x0040),
        STAT => Some(0x0048),
        TIMER => Some(0x0050),
        SERIAL => Some(0x0058),
        JOYPAD => Some(0x0060),
        _ => None,
    }
}

/// Returns the highest-priority (lowest) set bit of `pending`, or `None`.
pub fn highest_priority(pending: u8) -> Option<u8> {
    let masked = pending & ALL;
    if masked == 0 {
        None
    } else {
        Some(masked & masked.wrapping_neg())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_and_vectors() {
        assert_eq!(highest_priority(0), None);
        assert_eq!(highest_priority(0b1_0110), Some(STAT));
        assert_eq!(highest_priority(0xE0), None);
        assert_eq!(vector(TIMER), Some(0x50));
        assert_eq!(vector(0x03), None);
    }
}
