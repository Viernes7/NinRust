//! CGB VRAM DMA (HDMA1-HDMA5, 0xFF51-0xFF55): general-purpose and H-blank
//! transfers. Register state only; the bus performs the copies.

/// Bytes moved per block.
pub const BLOCK: u16 = 16;

/// HDMA register state.
#[derive(Debug, Clone)]
pub struct Hdma {
    src: u16,
    dst: u16,
    active: bool,
    /// Remaining blocks minus one (the low 7 bits of HDMA5).
    len: u8,
}

impl Hdma {
    /// Idle controller (HDMA5 reads 0xFF).
    pub fn new() -> Self {
        Self {
            src: 0,
            dst: 0x8000,
            active: false,
            len: 0x7F,
        }
    }

    /// Writes HDMA1-HDMA4 (0xFF51-0xFF54).
    pub fn write_reg(&mut self, addr: u16, value: u8) {
        match addr {
            0xFF51 => self.src = u16::from(value) << 8 | (self.src & 0x00FF),
            0xFF52 => self.src = (self.src & 0xFF00) | u16::from(value & 0xF0),
            0xFF53 => {
                self.dst = 0x8000 | u16::from(value & 0x1F) << 8 | (self.dst & 0x00FF);
            }
            0xFF54 => self.dst = (self.dst & 0xFF00) | u16::from(value & 0xF0),
            _ => {}
        }
    }

    /// HDMA5 read value.
    pub fn read5(&self) -> u8 {
        if self.active {
            self.len
        } else {
            0x80 | self.len
        }
    }

    /// Whether an H-blank transfer is running.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Source address of the next block.
    pub fn src(&self) -> u16 {
        self.src
    }

    /// Destination address (0x8000-0x9FFF) of the next block.
    pub fn dst(&self) -> u16 {
        self.dst
    }

    /// Prepares a general-purpose transfer of `(value & 0x7F) + 1` blocks.
    pub fn start_general(&mut self, value: u8) {
        self.len = value & 0x7F;
        self.active = false;
    }

    /// Starts an H-blank transfer of `(value & 0x7F) + 1` blocks.
    pub fn start_hblank(&mut self, value: u8) {
        self.len = value & 0x7F;
        self.active = true;
    }

    /// Cancels a running H-blank transfer, keeping the remaining count.
    pub fn cancel(&mut self) {
        self.active = false;
    }

    /// Advances addresses and the counter after one block was copied.
    pub fn advance_block(&mut self) {
        self.src = self.src.wrapping_add(BLOCK);
        self.dst = 0x8000 | (self.dst.wrapping_add(BLOCK) & 0x1FFF);
        if self.len == 0 {
            self.active = false;
            self.len = 0x7F;
        } else {
            self.len -= 1;
        }
    }

    /// Serializes `(src, dst, active, len)`.
    pub fn state(&self) -> (u16, u16, bool, u8) {
        (self.src, self.dst, self.active, self.len)
    }

    /// Restores a state from [`Hdma::state`], sanitising the values.
    pub fn set_state(&mut self, src: u16, dst: u16, active: bool, len: u8) {
        self.src = src;
        self.dst = 0x8000 | (dst & 0x1FF0);
        self.active = active;
        self.len = len & 0x7F;
    }
}

impl Default for Hdma {
    fn default() -> Self {
        Self::new()
    }
}
