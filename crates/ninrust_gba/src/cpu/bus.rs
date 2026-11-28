//! Memory interface between the CPU and the rest of the system.

/// Kind of bus cycle used for an access (decides the wait states).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    /// Non-sequential cycle (new address).
    NonSeq,
    /// Sequential cycle (address follows the previous access).
    Seq,
}

/// Everything the CPU needs from the system: memory, cycle accounting and IRQ line.
pub trait CpuBus {
    /// Read a byte.
    fn read8(&mut self, addr: u32, access: Access) -> u8;
    /// Read a halfword (address already halfword-aligned by the CPU).
    fn read16(&mut self, addr: u32, access: Access) -> u16;
    /// Read a word (address already word-aligned by the CPU).
    fn read32(&mut self, addr: u32, access: Access) -> u32;
    /// Write a byte.
    fn write8(&mut self, addr: u32, value: u8, access: Access);
    /// Write a halfword.
    fn write16(&mut self, addr: u32, value: u16, access: Access);
    /// Write a word.
    fn write32(&mut self, addr: u32, value: u32, access: Access);
    /// Internal (I) cycles.
    fn idle(&mut self, cycles: u32);
    /// IME && (IE & IF) != 0.
    fn irq_pending(&self) -> bool;
    /// Called just before every opcode fetch read, with its (aligned) address.
    fn code_fetching(&mut self, addr: u32) {
        let _ = addr;
    }
    /// Called after every opcode fetch with the address and the fetched value
    /// (Thumb: the halfword duplicated as `v | v << 16`), so the bus can track
    /// the prefetch / open-bus value.
    fn code_fetched(&mut self, addr: u32, value: u32) {
        let _ = (addr, value);
    }
}
