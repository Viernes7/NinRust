//! Cartridge loading, header detection and LoROM/HiROM/ExHiROM mapping (F9.5).

mod header;
mod mapping;

#[cfg(test)]
mod tests_cart;
#[cfg(test)]
mod tests_ref;

pub use header::{Chip, Layout, SnesHeader};

use crate::dsp1::Dsp1;
use mapping::{DspBoard, Target, decode, mirror};
use ninrust_core::{CoreError, CoreResult, StateReader, StateWriter};

/// A SNES cartridge: ROM, optional battery SRAM and optional DSP-1.
pub struct Cartridge {
    rom: Vec<u8>,
    sram: Vec<u8>,
    header: SnesHeader,
    board: Option<DspBoard>,
    dsp1: Option<Dsp1>,
    dirty: bool,
}

impl Cartridge {
    /// Builds a cartridge from a ROM image (a 512-byte copier header is removed).
    ///
    /// Rejects ROMs without a recognizable header and those needing a coprocessor
    /// other than the DSP-1.
    pub fn new(rom: &[u8]) -> CoreResult<Self> {
        if rom.is_empty() {
            return Err(CoreError::EmptyRom);
        }
        let (body, _) = header::strip_copier(rom);
        let header = header::parse(body)?;
        let (board, dsp1) = if header.chip == Chip::Dsp1 {
            let board = match header.layout {
                Layout::HiRom => DspBoard::Hi,
                _ if header.rom_size > 0x10_0000 => DspBoard::LoLarge,
                _ => DspBoard::LoSmall,
            };
            (Some(board), Some(Dsp1::new()))
        } else {
            (None, None)
        };
        Ok(Self {
            rom: body.to_vec(),
            sram: vec![0; header.sram_size],
            header,
            board,
            dsp1,
            dirty: false,
        })
    }

    /// Returns the parsed header.
    pub fn header(&self) -> &SnesHeader {
        &self.header
    }

    fn target(&self, addr: u32) -> Target {
        decode(
            self.header.layout,
            self.board,
            !self.sram.is_empty(),
            (addr >> 16) as u8,
            addr as u16,
        )
    }

    /// Reads a byte from a 24-bit address; `None` means not mapped (open bus).
    pub fn read(&mut self, addr: u32) -> Option<u8> {
        match self.target(addr) {
            Target::Rom(o) => self.rom.get(mirror(o, self.rom.len())).copied(),
            Target::Sram(o) => self.sram.get(mirror(o, self.sram.len())).copied(),
            Target::DspData => self.dsp1.as_mut().map(Dsp1::read_data),
            Target::DspStatus => self.dsp1.as_ref().map(Dsp1::read_status),
            Target::None => None,
        }
    }

    /// Writes a byte to a 24-bit address (SRAM and DSP-1 only; ROM is ignored).
    pub fn write(&mut self, addr: u32, value: u8) {
        match self.target(addr) {
            Target::Sram(o) => {
                let i = mirror(o, self.sram.len());
                if let Some(b) = self.sram.get_mut(i) {
                    *b = value;
                    self.dirty = true;
                }
            }
            Target::DspData => {
                if let Some(d) = self.dsp1.as_mut() {
                    d.write_data(value);
                }
            }
            _ => {}
        }
    }

    /// Returns the battery SRAM contents (empty when the cartridge has none).
    pub fn battery_ram(&self) -> &[u8] {
        &self.sram
    }

    /// Loads battery SRAM; the length must match exactly.
    pub fn load_battery_ram(&mut self, data: &[u8]) -> CoreResult<()> {
        if data.len() != self.sram.len() {
            return Err(CoreError::StateMismatch(format!(
                "SRAM size mismatch: expected {} bytes, got {}",
                self.sram.len(),
                data.len()
            )));
        }
        self.sram.copy_from_slice(data);
        self.dirty = false;
        Ok(())
    }

    /// Returns whether SRAM changed since the last call, and clears the flag.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Saves SRAM and DSP-1 state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_blob(&self.sram);
        w.write_bool(self.dirty);
        w.write_bool(self.dsp1.is_some());
        if let Some(d) = &self.dsp1 {
            d.save_state(w);
        }
    }

    /// Restores SRAM and DSP-1 state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let sram = r.read_blob()?;
        if sram.len() != self.sram.len() {
            return Err(CoreError::StateMismatch("SRAM size differs".to_string()));
        }
        self.sram.copy_from_slice(sram);
        self.dirty = r.read_bool()?;
        let has_dsp = r.read_bool()?;
        match (&mut self.dsp1, has_dsp) {
            (Some(d), true) => d.load_state(r),
            (None, false) => Ok(()),
            _ => Err(CoreError::StateMismatch(
                "DSP-1 presence differs".to_string(),
            )),
        }
    }
}
