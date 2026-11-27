//! Contract between the SM83 CPU and the rest of the machine.

/// Memory and timing interface seen by the CPU.
///
/// Every method that represents a machine cycle advances the whole system by
/// exactly one M-cycle (4 T-cycles at normal speed). The CPU never advances
/// time any other way, so instruction timing is the sum of its bus calls.
pub trait CpuBus {
    /// Reads one byte; consumes one M-cycle.
    fn read(&mut self, addr: u16) -> u8;
    /// Writes one byte; consumes one M-cycle.
    fn write(&mut self, addr: u16, value: u8);
    /// Internal CPU cycle without memory access; consumes one M-cycle.
    fn tick(&mut self);
    /// Returns `IE & IF & 0x1F` (interrupts requested and enabled). No cycle.
    fn pending_interrupts(&self) -> u8;
    /// Clears the given bit in IF when the CPU dispatches it. No cycle.
    fn acknowledge_interrupt(&mut self, bit: u8);
    /// Called by STOP after its operand byte. On CGB with KEY1 bit 0 armed,
    /// toggles the CPU speed, clears the armed bit and returns `true`;
    /// otherwise returns `false` and STOP stays a NOP. No cycle by itself.
    fn speed_switch(&mut self) -> bool {
        false
    }
}
