//! Contract between the PPU (2C02) and its memory: pattern tables and
//! nametables, both provided by the cartridge.

/// Why the PPU is accessing its bus. Mappers such as MMC5 select different
/// CHR banks for background and sprite fetches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchKind {
    /// Background fetch during rendering (nametable, attribute or pattern).
    Background,
    /// Sprite pattern fetch during rendering (dots 257-320, including the
    /// dummy fetches for empty sprite slots).
    Sprite,
    /// CPU access through PPUDATA ($2007).
    Cpu,
}

/// PPU address space 0x0000-0x3EFF (pattern tables 0x0000-0x1FFF,
/// nametables 0x2000-0x2FFF, mirror 0x3000-0x3EFF). Palette RAM
/// (0x3F00-0x3FFF) lives inside the PPU and never reaches this bus.
///
/// Every call puts `addr` on the PPU address bus, so mappers that watch
/// address line A12 (MMC3) see each access.
pub trait PpuBus {
    /// Reads one byte at `addr` (already masked to 0x0000-0x3EFF).
    fn ppu_read(&mut self, addr: u16, kind: FetchKind) -> u8;
    /// Writes one byte at `addr` (already masked to 0x0000-0x3EFF).
    fn ppu_write(&mut self, addr: u16, value: u8);
    /// The PPU address bus changed without a data access (second PPUADDR
    /// write, or the PPUDATA increment while not rendering). Default: no-op.
    fn set_address(&mut self, _addr: u16) {}
}
