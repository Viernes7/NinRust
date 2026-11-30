//! VDP memories: VRAM, CRAM and VSRAM.

/// VDP memories: 64 KiB VRAM, 64-entry CRAM and 40-entry VSRAM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdpMemory {
    /// Video RAM.
    pub vram: Box<[u8; 0x10000]>,
    /// Colour RAM (9-bit BGR values, format `0000BBB0GGG0RRR0`).
    pub cram: [u16; 64],
    /// Vertical scroll RAM (10-bit values).
    pub vsram: [u16; 40],
}

impl Default for VdpMemory {
    fn default() -> Self {
        Self {
            vram: Box::new([0; 0x10000]),
            cram: [0; 64],
            vsram: [0; 40],
        }
    }
}

impl VdpMemory {
    /// Writes a word to VRAM. An odd address swaps the two bytes.
    pub fn write_vram_word(&mut self, addr: u16, value: u16) {
        let base = usize::from(addr & 0xFFFE);
        let [hi, lo] = if addr & 1 == 1 {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        };
        self.vram[base] = hi;
        self.vram[base | 1] = lo;
    }

    /// Reads the big-endian VRAM word at the even-aligned address.
    pub fn read_vram_word(&self, addr: u16) -> u16 {
        let base = usize::from(addr & 0xFFFE);
        u16::from_be_bytes([self.vram[base], self.vram[base | 1]])
    }

    /// Writes a CRAM entry (the byte address is `addr`).
    pub fn write_cram(&mut self, addr: u16, value: u16) {
        self.cram[usize::from((addr >> 1) & 0x3F)] = value & 0x0EEE;
    }

    /// Reads a CRAM entry.
    pub fn read_cram(&self, addr: u16) -> u16 {
        self.cram[usize::from((addr >> 1) & 0x3F)]
    }

    /// Writes a VSRAM entry; addresses past the 40 entries are ignored.
    pub fn write_vsram(&mut self, addr: u16, value: u16) {
        if let Some(slot) = self.vsram.get_mut(usize::from((addr >> 1) & 0x7F)) {
            *slot = value & 0x07FF;
        }
    }

    /// Reads a VSRAM entry (0 past the 40 entries).
    pub fn read_vsram(&self, addr: u16) -> u16 {
        self.vsram
            .get(usize::from((addr >> 1) & 0x7F))
            .copied()
            .unwrap_or(0)
    }
}
