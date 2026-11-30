//! Serial I2C EEPROM (X24C01 and 24C02-24C16) wired to the cartridge bus.
//!
//! The 68000 drives SDA and SCL through bits of a cartridge address (see
//! [`Layout`]) and reads SDA back. The chip is modelled at line level: START and STOP
//! are SDA edges while SCL is high, bits are sampled on SCL rising edges (MSB first)
//! and the chip changes its output on SCL falling edges. The bus is wired-AND: the
//! level read back is the master's SDA ANDed with the chip's output.

use super::eeprom_db::{Chip, Layout};
use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

/// What the chip is doing between START and STOP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// After STOP (or reset): ignores clocks until START.
    Standby,
    /// Receiving the first byte after START.
    Addr,
    /// Receiving the word address (mode 2 write).
    WordAddr,
    /// Receiving data bytes to store.
    Write,
    /// Sending data bytes to the master.
    Read,
    /// Not addressed (wrong device byte or master NACK): waits for START/STOP.
    Ignore,
}

impl Phase {
    fn to_u8(self) -> u8 {
        match self {
            Phase::Standby => 0,
            Phase::Addr => 1,
            Phase::WordAddr => 2,
            Phase::Write => 3,
            Phase::Read => 4,
            Phase::Ignore => 5,
        }
    }

    fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0 => Phase::Standby,
            1 => Phase::Addr,
            2 => Phase::WordAddr,
            3 => Phase::Write,
            4 => Phase::Read,
            5 => Phase::Ignore,
            _ => return None,
        })
    }
}

/// A serial EEPROM with its pin wiring.
#[derive(Debug, Clone)]
pub struct Eeprom {
    chip: Chip,
    layout: Layout,
    data: Vec<u8>,
    dirty: bool,
    /// SCL level driven by the master.
    scl: bool,
    /// SDA level driven by the master.
    sda: bool,
    /// Chip output: `true` = released (high), `false` = pulling SDA low.
    out: bool,
    phase: Phase,
    /// Phase entered after the current byte's ACK clock.
    next: Phase,
    /// SCL rising edges seen in the current byte (0-9).
    bit: u8,
    /// Receive or transmit shift register.
    shift: u8,
    /// The chip acknowledges the byte just received.
    ack: bool,
    /// The master acknowledged the byte just sent.
    master_ack: bool,
    /// Current memory address.
    ptr: usize,
}

impl Eeprom {
    /// Creates an erased chip (all cells `0xFF`) in standby.
    pub fn new(chip: Chip, layout: Layout) -> Self {
        Self {
            chip,
            layout,
            data: vec![0xFF; chip.size()],
            dirty: false,
            scl: true,
            sda: true,
            out: true,
            phase: Phase::Standby,
            next: Phase::Standby,
            bit: 0,
            shift: 0,
            ack: false,
            master_ack: false,
            ptr: 0,
        }
    }

    /// The chip model.
    pub fn chip(&self) -> Chip {
        self.chip
    }

    /// The pin wiring.
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Memory contents (exact chip size).
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Restores contents (extra bytes ignored, missing bytes keep their value).
    pub fn load_data(&mut self, bytes: &[u8]) {
        let n = self.data.len().min(bytes.len());
        self.data[..n].copy_from_slice(&bytes[..n]);
        self.dirty = false;
    }

    /// Returns whether the contents changed since the last call.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    fn in_window(window: (u32, u32), odd: bool, addr: u32) -> bool {
        (window.0..=window.1).contains(&addr) && (addr & 1 == 1) == odd
    }

    /// True when a byte read at `addr` returns the SDA line.
    pub fn claims_read(&self, addr: u32) -> bool {
        Self::in_window(self.layout.read, self.layout.read_odd, addr)
    }

    /// True when a byte write at `addr` drives SDA and SCL.
    pub fn claims_write(&self, addr: u32) -> bool {
        Self::in_window(self.layout.write, self.layout.write_odd, addr)
    }

    /// Current SDA level (master ANDed with chip).
    pub fn line(&self) -> bool {
        self.sda && self.out
    }

    /// Byte returned for a claimed read: the SDA bit, other bits 0.
    pub fn read_byte(&self) -> u8 {
        u8::from(self.line()) << self.layout.sda_out
    }

    /// Handles a claimed byte write: extracts SDA and SCL and clocks the chip.
    pub fn write_byte(&mut self, value: u8) {
        let sda = value >> self.layout.sda_in & 1 != 0;
        let scl = value >> self.layout.scl & 1 != 0;
        self.update(sda, scl);
    }

    /// Applies new master levels, detecting START, STOP and SCL edges.
    pub fn update(&mut self, sda: bool, scl: bool) {
        let (old_sda, old_scl) = (self.sda, self.scl);
        self.sda = sda;
        self.scl = scl;
        match (old_scl, scl) {
            (true, true) if old_sda != sda => {
                if sda {
                    self.stop();
                } else {
                    self.start();
                }
            }
            (false, true) => self.rising(),
            (true, false) => self.falling(),
            _ => {}
        }
    }

    fn start(&mut self) {
        self.phase = Phase::Addr;
        self.bit = 0;
        self.shift = 0;
        self.out = true;
    }

    fn stop(&mut self) {
        self.phase = Phase::Standby;
        self.bit = 0;
        self.out = true;
    }

    fn rising(&mut self) {
        match self.phase {
            Phase::Addr | Phase::WordAddr | Phase::Write => {
                if self.bit < 8 {
                    self.shift = self.shift << 1 | u8::from(self.sda);
                    self.bit += 1;
                    if self.bit == 8 {
                        self.byte_received();
                    }
                } else if self.bit == 8 {
                    self.bit = 9;
                }
            }
            Phase::Read => {
                if self.bit < 8 {
                    self.bit += 1;
                } else if self.bit == 8 {
                    self.master_ack = !self.sda;
                    self.bit = 9;
                }
            }
            Phase::Standby | Phase::Ignore => {}
        }
    }

    fn falling(&mut self) {
        match self.phase {
            Phase::Addr | Phase::WordAddr | Phase::Write => match self.bit {
                8 => self.out = !self.ack,
                9 => {
                    self.out = true;
                    self.bit = 0;
                    self.shift = 0;
                    self.phase = if self.ack { self.next } else { Phase::Ignore };
                    if self.phase == Phase::Read {
                        self.load_read_byte();
                    }
                }
                _ => {}
            },
            Phase::Read => match self.bit {
                0..=7 => self.out = self.shift >> (7 - self.bit) & 1 != 0,
                8 => self.out = true,
                _ => {
                    self.ptr = (self.ptr + 1) % self.data.len();
                    self.bit = 0;
                    if self.master_ack {
                        self.load_read_byte();
                    } else {
                        self.out = true;
                        self.phase = Phase::Ignore;
                    }
                }
            },
            Phase::Standby | Phase::Ignore => {}
        }
    }

    /// Loads the byte at the current address and drives its MSB.
    fn load_read_byte(&mut self) {
        self.shift = self.data[self.ptr];
        self.bit = 0;
        self.out = self.shift & 0x80 != 0;
    }

    /// Decodes the byte completed by the 8th rising edge and decides the ACK.
    fn byte_received(&mut self) {
        let byte = self.shift;
        self.ack = true;
        match self.phase {
            Phase::Addr if self.chip.is_mode1() => {
                self.ptr = usize::from(byte >> 1);
                self.next = if byte & 1 != 0 {
                    Phase::Read
                } else {
                    Phase::Write
                };
            }
            Phase::Addr => {
                if byte >> 4 == 0b1010 {
                    let block = usize::from((byte >> 1 & 7) & self.chip.block_mask());
                    self.ptr = block << 8 | (self.ptr & 0xFF);
                    self.next = if byte & 1 != 0 {
                        Phase::Read
                    } else {
                        Phase::WordAddr
                    };
                } else {
                    self.ack = false;
                }
            }
            Phase::WordAddr => {
                self.ptr = self.ptr & !0xFF | usize::from(byte);
                self.next = Phase::Write;
            }
            Phase::Write => {
                if self.data[self.ptr] != byte {
                    self.data[self.ptr] = byte;
                    self.dirty = true;
                }
                let page = self.chip.page();
                self.ptr = self.ptr & !(page - 1) | (self.ptr + 1) & (page - 1);
                self.next = Phase::Write;
            }
            _ => {}
        }
    }

    /// Appends contents and bus state to a save state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_blob(&self.data);
        w.write_bool(self.scl);
        w.write_bool(self.sda);
        w.write_bool(self.out);
        w.write_u8(self.phase.to_u8());
        w.write_u8(self.next.to_u8());
        w.write_u8(self.bit);
        w.write_u8(self.shift);
        w.write_bool(self.ack);
        w.write_bool(self.master_ack);
        w.write_u16(self.ptr as u16);
    }

    /// Restores [`Eeprom::save_state`] output; the chip size must match.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let blob = r.read_blob()?;
        if blob.len() != self.data.len() {
            return Err(CoreError::StateMismatch("EEPROM size".into()));
        }
        self.data.copy_from_slice(blob);
        self.scl = r.read_bool()?;
        self.sda = r.read_bool()?;
        self.out = r.read_bool()?;
        let bad = || CoreError::StateMismatch("EEPROM phase".into());
        self.phase = Phase::from_u8(r.read_u8()?).ok_or_else(bad)?;
        self.next = Phase::from_u8(r.read_u8()?).ok_or_else(bad)?;
        self.bit = r.read_u8()?.min(9);
        self.shift = r.read_u8()?;
        self.ack = r.read_bool()?;
        self.master_ack = r.read_bool()?;
        self.ptr = usize::from(r.read_u16()?) % self.data.len();
        self.dirty = false;
        Ok(())
    }
}
