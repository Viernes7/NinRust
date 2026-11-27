//! Contract between the 6502 CPU (2A03) and the rest of the machine.

/// Interrupt inputs as seen by the CPU's polling logic.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InterruptLines {
    /// An NMI edge (PPU NMI output going from low to high) is latched and
    /// not yet acknowledged.
    pub nmi: bool,
    /// The IRQ line is asserted (level-triggered; APU or cartridge).
    pub irq: bool,
}

/// Memory and timing interface seen by the CPU.
///
/// Every `read` and `write` advances the whole system by exactly one CPU
/// cycle; the 6502 accesses the bus on every cycle (dummy reads included),
/// so instruction timing is the number of bus calls. The CPU never advances
/// time any other way.
pub trait CpuBus {
    /// Reads one byte; consumes one CPU cycle.
    fn read(&mut self, addr: u16) -> u8;
    /// Writes one byte; consumes one CPU cycle.
    fn write(&mut self, addr: u16, value: u8);
    /// Interrupt lines as they were *before* the most recent cycle. Checking
    /// this after an instruction's last bus access therefore reproduces the
    /// 6502 polling on the second-to-last cycle. No cycle.
    fn interrupts(&self) -> InterruptLines;
    /// Clears the latched NMI edge; called once the CPU commits to the NMI
    /// vector. No cycle.
    fn acknowledge_nmi(&mut self);
}
