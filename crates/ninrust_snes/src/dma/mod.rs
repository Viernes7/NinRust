//! General-purpose DMA and HDMA, registers `$4300-$437F` (F9.7).

/// Buses seen by the DMA controller.
pub trait DmaBus {
    /// Reads the A-bus (24-bit address).
    fn read_a(&mut self, addr: u32) -> u8;
    /// Writes the A-bus (24-bit address).
    fn write_a(&mut self, addr: u32, value: u8);
    /// Reads the B-bus (`$21xx` low byte).
    fn read_b(&mut self, reg: u8) -> u8;
    /// Writes the B-bus (`$21xx` low byte).
    fn write_b(&mut self, reg: u8, value: u8);
}

mod channel;
mod controller;
mod hdma;
#[cfg(test)]
mod tests_dma;
#[cfg(test)]
mod tests_hdma;

pub use controller::Dma;
