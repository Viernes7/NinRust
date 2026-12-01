//! Bus interface seen by the SPC700.

/// Memory interface of the SPC700. Each call is exactly one SMP cycle.
pub trait SmpBus {
    /// Reads one byte.
    fn read(&mut self, addr: u16) -> u8;
    /// Writes one byte.
    fn write(&mut self, addr: u16, value: u8);
    /// One internal cycle.
    fn idle(&mut self);
}
