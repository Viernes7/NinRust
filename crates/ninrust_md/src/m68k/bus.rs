//! Bus interface the 68000 uses to reach memory, peripherals and interrupts.

/// System bus seen by the 68000. Addresses are already masked to 24 bits.
pub trait M68kBus {
    /// Reads a byte.
    fn read8(&mut self, addr: u32) -> u8;
    /// Reads a 16-bit word (`addr` is even).
    fn read16(&mut self, addr: u32) -> u16;
    /// Writes a byte.
    fn write8(&mut self, addr: u32, value: u8);
    /// Writes a 16-bit word (`addr` is even).
    fn write16(&mut self, addr: u32, value: u16);
    /// Pending interrupt priority level, 0..=7.
    fn interrupt_level(&self) -> u8;
    /// Acknowledges an autovectored interrupt of the given level.
    fn acknowledge_interrupt(&mut self, level: u8);
}
