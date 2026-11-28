//! Serial EEPROM (512 B or 8 KiB) driven one bit per 16-bit access.
//!
//! Size handling: DMA3 announces each burst length through
//! [`Eeprom::transfer_len`]. A request of 9 or 73 bits means a 6-bit address
//! (512 B), 17 or 81 bits a 14-bit address (8 KiB). If the size is still
//! unknown at the first raw access, 8 KiB is assumed (the common case for
//! games whose first transfer is not announced).

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

/// Size of a small EEPROM in bytes.
pub const SIZE_512: usize = 512;
/// Size of a large EEPROM in bytes.
pub const SIZE_8K: usize = 8192;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    /// Collecting request bits; reads return 1 (ready).
    Idle,
    /// Streaming the 68 bits of a read response.
    ReadOut,
}

/// EEPROM backup memory.
#[derive(Clone)]
pub struct Eeprom {
    data: Vec<u8>,
    /// Size is fixed (by hint, save file or first access).
    known: bool,
    mode: Mode,
    rx: u128,
    rx_len: u32,
    block: usize,
    pos: u32,
}

impl Default for Eeprom {
    fn default() -> Self {
        Self::new()
    }
}

impl Eeprom {
    /// Creates an erased EEPROM of still-unknown size (8 KiB storage).
    pub fn new() -> Self {
        Self {
            data: vec![0xFF; SIZE_8K],
            known: false,
            mode: Mode::Idle,
            rx: 0,
            rx_len: 0,
            block: 0,
            pos: 0,
        }
    }

    /// The memory at its current size.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    fn address_bits(&self) -> u32 {
        if self.data.len() == SIZE_512 { 6 } else { 14 }
    }

    fn fix_size(&mut self, size: usize) {
        self.data.resize(size, 0xFF);
        self.known = true;
    }

    /// Replaces the memory with a 512 B or 8 KiB image.
    pub fn load(&mut self, src: &[u8]) -> CoreResult<()> {
        if src.len() != SIZE_512 && src.len() != SIZE_8K {
            return Err(CoreError::StateMismatch(format!(
                "EEPROM save must be 512 or 8192 bytes, got {}",
                src.len()
            )));
        }
        self.data = src.to_vec();
        self.known = true;
        Ok(())
    }

    /// DMA burst length hint; fixes the size while it is unknown.
    pub fn transfer_len(&mut self, len: u32) {
        if !self.known {
            match len {
                9 | 73 => self.fix_size(SIZE_512),
                17 | 81 => self.fix_size(SIZE_8K),
                _ => {}
            }
        }
        if matches!(len, 9 | 17 | 73 | 81) {
            self.mode = Mode::Idle;
            self.rx_len = 0;
        }
    }

    /// Reads one bit (bit 0 of the halfword; the rest reads as 0).
    pub fn read(&mut self) -> u16 {
        if self.mode != Mode::ReadOut {
            return 1;
        }
        let pos = self.pos;
        self.pos += 1;
        if self.pos >= 68 {
            self.mode = Mode::Idle;
        }
        if pos < 4 {
            return 0;
        }
        let bit = (pos - 4) as usize;
        let byte = self.data[self.block * 8 + bit / 8];
        u16::from((byte >> (7 - bit % 8)) & 1)
    }

    /// Writes one bit; returns true when memory contents changed.
    pub fn write(&mut self, v: u16) -> bool {
        if !self.known {
            self.fix_size(SIZE_8K);
        }
        if self.mode == Mode::ReadOut {
            self.mode = Mode::Idle;
            self.rx_len = 0;
        }
        if self.rx_len == 0 {
            self.rx = 0;
        }
        self.rx = (self.rx << 1) | u128::from(v & 1);
        self.rx_len += 1;
        if self.rx_len == 1 {
            if self.rx == 0 {
                self.rx_len = 0; // a request starts with a 1 bit
            }
            return false;
        }
        let abits = self.address_bits();
        let mask = (1u128 << abits) - 1;
        let blocks = self.data.len() / 8;
        if (self.rx >> (self.rx_len - 2)) & 1 == 1 {
            // Read request: 1 1 + address + 0.
            if self.rx_len == 3 + abits {
                self.block = ((self.rx >> 1) & mask) as usize & (blocks - 1);
                self.mode = Mode::ReadOut;
                self.pos = 0;
                self.rx_len = 0;
            }
            return false;
        }
        // Write request: 1 0 + address + 64 data bits + 0.
        if self.rx_len != 2 + abits + 64 + 1 {
            return false;
        }
        let block = ((self.rx >> 65) & mask) as usize & (blocks - 1);
        let bytes = ((self.rx >> 1) as u64).to_be_bytes();
        let dst = &mut self.data[block * 8..block * 8 + 8];
        let changed = dst != bytes;
        dst.copy_from_slice(&bytes);
        self.rx_len = 0;
        changed
    }

    /// Serializes memory and protocol state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_blob(&self.data);
        w.write_bool(self.known);
        w.write_bool(self.mode == Mode::ReadOut);
        w.write_u64((self.rx >> 64) as u64);
        w.write_u64(self.rx as u64);
        w.write_u32(self.rx_len);
        w.write_u32(self.block as u32);
        w.write_u32(self.pos);
    }

    /// Restores what [`Eeprom::save_state`] wrote.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let blob = r.read_blob()?;
        if blob.len() != SIZE_512 && blob.len() != SIZE_8K {
            return Err(CoreError::StateCorrupted("bad EEPROM size".into()));
        }
        self.data = blob.to_vec();
        self.known = r.read_bool()?;
        self.mode = if r.read_bool()? {
            Mode::ReadOut
        } else {
            Mode::Idle
        };
        let hi = u128::from(r.read_u64()?);
        self.rx = (hi << 64) | u128::from(r.read_u64()?);
        self.rx_len = r.read_u32()?;
        self.block = r.read_u32()? as usize;
        self.pos = r.read_u32()?;
        if self.rx_len > 81 || self.block >= self.data.len() / 8 || self.pos > 68 {
            return Err(CoreError::StateCorrupted(
                "bad EEPROM protocol state".into(),
            ));
        }
        Ok(())
    }
}
