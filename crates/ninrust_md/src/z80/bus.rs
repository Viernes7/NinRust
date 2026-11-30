//! Bus interface the Z80 core uses to reach memory, I/O ports and INT.

/// Everything outside the Z80 core. Port accesses on the Mega Drive read
/// `0xFF` and ignore writes.
pub trait Z80Bus {
    /// Reads a byte from memory.
    fn read(&mut self, addr: u16) -> u8;
    /// Writes a byte to memory.
    fn write(&mut self, addr: u16, value: u8);
    /// Reads an I/O port (full 16-bit address bus).
    fn port_in(&mut self, port: u16) -> u8;
    /// Writes an I/O port (full 16-bit address bus).
    fn port_out(&mut self, port: u16, value: u8);
    /// Level of the INT line (true = asserted).
    fn int_line(&self) -> bool;
}
