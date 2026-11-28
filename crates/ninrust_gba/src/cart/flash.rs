//! 64 KiB / 128 KiB flash chip with its command state machine.

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

const BANK_SIZE: usize = 0x1_0000;
const SECTOR_SIZE: usize = 0x1000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Idle,
    Got5555,
    Got2aaa,
    Program,
    Bank,
}

impl Phase {
    fn to_u8(self) -> u8 {
        self as u8
    }

    fn from_u8(v: u8) -> CoreResult<Self> {
        Ok(match v {
            0 => Self::Idle,
            1 => Self::Got5555,
            2 => Self::Got2aaa,
            3 => Self::Program,
            4 => Self::Bank,
            _ => return Err(CoreError::StateCorrupted("bad flash phase".into())),
        })
    }
}

/// Flash backup memory.
#[derive(Clone)]
pub struct Flash {
    data: Vec<u8>,
    big: bool,
    phase: Phase,
    id_mode: bool,
    erase_pending: bool,
    bank: usize,
}

impl Flash {
    /// Creates an erased chip (`big` = 128 KiB Sanyo, else 64 KiB Panasonic).
    pub fn new(big: bool) -> Self {
        let size = if big { 2 * BANK_SIZE } else { BANK_SIZE };
        Self {
            data: vec![0xFF; size],
            big,
            phase: Phase::Idle,
            id_mode: false,
            erase_pending: false,
            bank: 0,
        }
    }

    /// The whole memory.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Replaces the memory (length must match the chip).
    pub fn load(&mut self, src: &[u8]) -> CoreResult<()> {
        if src.len() != self.data.len() {
            return Err(CoreError::StateMismatch(format!(
                "flash save must be {} bytes, got {}",
                self.data.len(),
                src.len()
            )));
        }
        self.data.copy_from_slice(src);
        Ok(())
    }

    /// Reads a byte (ID mode exposes manufacturer/device).
    pub fn read(&self, addr: u32) -> u8 {
        let off = (addr & 0xFFFF) as usize;
        if self.id_mode && off < 2 {
            let (man, dev) = if self.big { (0x62, 0x13) } else { (0x32, 0x1B) };
            return if off == 0 { man } else { dev };
        }
        self.data[self.bank * BANK_SIZE + off]
    }

    /// Handles a write; returns true when memory contents changed.
    pub fn write(&mut self, addr: u32, v: u8) -> bool {
        let off = (addr & 0xFFFF) as usize;
        match self.phase {
            Phase::Idle if off == 0x5555 && v == 0xAA => self.phase = Phase::Got5555,
            Phase::Got5555 if off == 0x2AAA && v == 0x55 => self.phase = Phase::Got2aaa,
            Phase::Got2aaa => return self.command(off, v),
            Phase::Program => {
                self.phase = Phase::Idle;
                let slot = &mut self.data[self.bank * BANK_SIZE + off];
                let changed = *slot != v;
                *slot = v;
                return changed;
            }
            Phase::Bank => {
                if off == 0 && self.big {
                    self.bank = usize::from(v & 1);
                }
                self.phase = Phase::Idle;
            }
            Phase::Idle if v == 0xF0 => {
                self.id_mode = false;
                self.erase_pending = false;
            }
            _ => {
                self.phase = Phase::Idle;
                self.erase_pending = false;
            }
        }
        false
    }

    fn command(&mut self, off: usize, v: u8) -> bool {
        self.phase = Phase::Idle;
        if self.erase_pending {
            self.erase_pending = false;
            if off == 0x5555 && v == 0x10 {
                return self.erase(0, self.data.len());
            }
            if v == 0x30 {
                let start = self.bank * BANK_SIZE + (off & !(SECTOR_SIZE - 1));
                return self.erase(start, SECTOR_SIZE);
            }
            return false;
        }
        if off != 0x5555 {
            return false;
        }
        match v {
            0x90 => self.id_mode = true,
            0xF0 => self.id_mode = false,
            0x80 => self.erase_pending = true,
            0xA0 => self.phase = Phase::Program,
            0xB0 if self.big => self.phase = Phase::Bank,
            _ => {}
        }
        false
    }

    fn erase(&mut self, start: usize, len: usize) -> bool {
        let area = &mut self.data[start..start + len];
        let changed = area.iter().any(|&b| b != 0xFF);
        area.fill(0xFF);
        changed
    }

    /// Serializes memory and command state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_blob(&self.data);
        w.write_u8(self.phase.to_u8());
        w.write_bool(self.id_mode);
        w.write_bool(self.erase_pending);
        w.write_u8(self.bank as u8);
    }

    /// Restores what [`Flash::save_state`] wrote.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let blob = r.read_blob()?;
        self.load(blob)?;
        self.phase = Phase::from_u8(r.read_u8()?)?;
        self.id_mode = r.read_bool()?;
        self.erase_pending = r.read_bool()?;
        self.bank = usize::from(r.read_u8()? & 1);
        if !self.big {
            self.bank = 0;
        }
        Ok(())
    }
}
