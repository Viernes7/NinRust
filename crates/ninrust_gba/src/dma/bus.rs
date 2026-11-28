//! Memory interface used by the DMA controller.

use crate::cpu::bus::Access;

/// Everything DMA needs from the system.
pub trait DmaBus {
    /// Reads a halfword (address aligned).
    fn dma_read16(&mut self, addr: u32, access: Access) -> u16;
    /// Reads a word (address aligned).
    fn dma_read32(&mut self, addr: u32, access: Access) -> u32;
    /// Writes a halfword.
    fn dma_write16(&mut self, addr: u32, value: u16, access: Access);
    /// Writes a word.
    fn dma_write32(&mut self, addr: u32, value: u32, access: Access);
    /// Called before a channel starts a burst (lets the cart size the EEPROM,
    /// adds the 2 internal cycles).
    fn dma_start(&mut self, channel: usize, src: u32, dst: u32, count: u32) {
        let _ = (channel, src, dst, count);
    }
}
