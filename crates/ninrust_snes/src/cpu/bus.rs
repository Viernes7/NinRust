//! Bus interface seen by the 65C816.

/// Memory and interrupt interface of the 65C816.
///
/// Every call is one CPU cycle; the implementation adds its access time.
pub trait CpuBus {
    /// Reads one byte from a 24-bit address.
    fn read(&mut self, addr: u32) -> u8;
    /// Writes one byte to a 24-bit address.
    fn write(&mut self, addr: u32, value: u8);
    /// One internal operation (6 MCLK).
    fn idle(&mut self);
    /// Returns true once per NMI edge and clears it.
    fn nmi_pending(&mut self) -> bool;
    /// Level of the IRQ line.
    fn irq_line(&self) -> bool;
}
