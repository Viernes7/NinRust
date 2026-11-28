//! Untimed memory interface used by the HLE BIOS routines.

/// Memory access without timing (the real bus implements this later).
pub trait HleBus {
    /// Read a byte.
    fn read8(&mut self, addr: u32) -> u8;
    /// Read a halfword.
    fn read16(&mut self, addr: u32) -> u16;
    /// Read a word.
    fn read32(&mut self, addr: u32) -> u32;
    /// Write a byte.
    fn write8(&mut self, addr: u32, v: u8);
    /// Write a halfword.
    fn write16(&mut self, addr: u32, v: u16);
    /// Write a word.
    fn write32(&mut self, addr: u32, v: u32);
}
