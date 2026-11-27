//! OAM DMA (register 0xFF46).
//!
//! Real hardware blocks the CPU from most buses during the transfer; here only
//! OAM reads are blocked (they return 0xFF). Other bus conflicts are NOT emulated.

use ninrust_core::{CoreResult, StateReader, StateWriter};

/// Bytes copied by one transfer.
const OAM_SIZE: u8 = 160;

/// OAM DMA controller.
#[derive(Debug, Clone, Default)]
pub struct OamDma {
    last_value: u8,
    source: u16,
    /// Startup delay pending (first M-cycle after the write).
    starting: bool,
    running: bool,
    index: u8,
}

impl OamDma {
    /// Creates an idle controller.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the last value written to 0xFF46.
    pub fn read(&self) -> u8 {
        self.last_value
    }

    /// Starts (or restarts) a transfer from `value << 8`.
    pub fn write(&mut self, value: u8) {
        self.last_value = value;
        let page = if value >= 0xE0 { value - 0x20 } else { value };
        self.source = u16::from(page) << 8;
        self.starting = true;
        self.running = false;
        self.index = 0;
    }

    /// Whether OAM is currently blocked for the CPU.
    pub fn is_active(&self) -> bool {
        self.running
    }

    /// Advances one M-cycle; returns `(oam_index, source_address)` to copy, if any.
    pub fn step(&mut self) -> Option<(u8, u16)> {
        if self.starting {
            self.starting = false;
            self.running = true;
            return None;
        }
        if !self.running {
            return None;
        }
        let item = (self.index, self.source.wrapping_add(u16::from(self.index)));
        self.index += 1;
        if self.index >= OAM_SIZE {
            self.running = false;
        }
        Some(item)
    }

    /// Serializes the DMA state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.last_value);
        w.write_u16(self.source);
        w.write_bool(self.starting);
        w.write_bool(self.running);
        w.write_u8(self.index);
    }

    /// Restores the DMA state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.last_value = r.read_u8()?;
        self.source = r.read_u16()?;
        self.starting = r.read_bool()?;
        self.running = r.read_bool()?;
        self.index = r.read_u8()?.min(OAM_SIZE);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_160_bytes_after_161_m_cycles() {
        let mut d = OamDma::new();
        d.write(0xC1);
        let mut copied = Vec::new();
        for i in 1..=161 {
            if let Some(c) = d.step() {
                copied.push(c);
            }
            if i == 1 {
                assert!(d.is_active());
            }
        }
        assert_eq!(copied.len(), 160);
        assert_eq!(copied[0], (0, 0xC100));
        assert_eq!(copied[159], (159, 0xC19F));
        assert!(!d.is_active());
        assert!(d.step().is_none());
        assert_eq!(d.read(), 0xC1);
    }

    #[test]
    fn echo_source_maps_to_wram() {
        let mut d = OamDma::new();
        d.write(0xF0);
        d.step();
        assert_eq!(d.step(), Some((0, 0xD000)));
    }
}
