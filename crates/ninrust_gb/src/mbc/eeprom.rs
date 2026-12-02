//! 93LC56 serial EEPROM (256 bytes, 16-bit organisation) as wired on MBC7.
//!
//! The game bit-bangs the chip through one register: CS (bit 7), CLK (bit 6),
//! DI (bit 1) and DO (bit 0, read back). Words are stored big-endian (the high
//! byte is the first one shifted out). Programming completes instantly, so DO
//! reads 1 (ready) as soon as a write finishes.

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

/// Size of the EEPROM in bytes.
pub const EEPROM_SIZE: usize = 256;
/// Number of 16-bit words.
const WORDS: u8 = 128;
/// Bits in a command after the start bit: 2 opcode bits plus 7 address bits.
const COMMAND_BITS: u8 = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Waiting for the start bit.
    Idle,
    /// Shifting in opcode and address.
    Command,
    /// Shifting out data words.
    ReadOut,
    /// Shifting in the 16 data bits of WRITE or WRAL.
    WriteData,
}

impl Phase {
    fn to_u8(self) -> u8 {
        match self {
            Phase::Idle => 0,
            Phase::Command => 1,
            Phase::ReadOut => 2,
            Phase::WriteData => 3,
        }
    }

    fn from_u8(v: u8) -> CoreResult<Self> {
        match v {
            0 => Ok(Phase::Idle),
            1 => Ok(Phase::Command),
            2 => Ok(Phase::ReadOut),
            3 => Ok(Phase::WriteData),
            _ => Err(CoreError::StateCorrupted(
                "Invalid EEPROM phase in the save state.".to_string(),
            )),
        }
    }
}

/// 93LC56 state machine plus its contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eeprom {
    data: [u8; EEPROM_SIZE],
    clk: bool,
    do_bit: bool,
    write_enabled: bool,
    phase: Phase,
    shift: u16,
    count: u8,
    /// 1 = WRITE, 0 = WRAL while in `WriteData`.
    op: u8,
    addr: u8,
    dirty: bool,
}

impl Default for Eeprom {
    fn default() -> Self {
        Self::new()
    }
}

impl Eeprom {
    /// Creates an erased EEPROM (all bytes 0xFF), write-protected.
    pub fn new() -> Self {
        Self {
            data: [0xFF; EEPROM_SIZE],
            clk: false,
            do_bit: true,
            write_enabled: false,
            phase: Phase::Idle,
            shift: 0,
            count: 0,
            op: 0,
            addr: 0,
            dirty: false,
        }
    }

    /// The 256 bytes of contents.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// Replaces the contents; the length must be exactly 256 bytes.
    pub fn load(&mut self, data: &[u8]) -> CoreResult<()> {
        if data.len() != EEPROM_SIZE {
            return Err(CoreError::StateMismatch(
                "The save file does not match this cartridge.".to_string(),
            ));
        }
        self.data.copy_from_slice(data);
        Ok(())
    }

    /// Returns and clears the "contents written" flag.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Current DO output.
    pub fn do_bit(&self) -> bool {
        self.do_bit
    }

    fn word(&self, addr: u8) -> u16 {
        let i = usize::from(addr % WORDS) * 2;
        u16::from_be_bytes([self.data[i], self.data[i + 1]])
    }

    fn set_word(&mut self, addr: u8, value: u16) {
        let i = usize::from(addr % WORDS) * 2;
        self.data[i..i + 2].copy_from_slice(&value.to_be_bytes());
        self.dirty = true;
    }

    fn finish(&mut self) {
        self.phase = Phase::Idle;
        self.count = 0;
        self.do_bit = true;
    }

    /// Handles a write to the serial port register (CS bit 7, CLK bit 6, DI bit 1).
    pub fn write_port(&mut self, value: u8) {
        let cs = value & 0x80 != 0;
        let clk = value & 0x40 != 0;
        let di = value & 0x02 != 0;
        let rising = clk && !self.clk;
        self.clk = clk;
        if !cs {
            self.finish();
        } else if rising {
            self.clock(di);
        }
    }

    fn clock(&mut self, di: bool) {
        match self.phase {
            Phase::Idle => {
                if di {
                    self.phase = Phase::Command;
                    self.shift = 0;
                    self.count = 0;
                }
            }
            Phase::Command => {
                self.shift = (self.shift << 1) | u16::from(di);
                self.count += 1;
                if self.count == COMMAND_BITS {
                    self.decode();
                }
            }
            Phase::ReadOut => {
                if self.count == 16 {
                    self.addr = self.addr.wrapping_add(1) % WORDS;
                    self.shift = self.word(self.addr);
                    self.count = 0;
                }
                self.do_bit = self.shift & 0x8000 != 0;
                self.shift <<= 1;
                self.count += 1;
            }
            Phase::WriteData => {
                self.shift = (self.shift << 1) | u16::from(di);
                self.count += 1;
                if self.count == 16 {
                    self.program();
                }
            }
        }
    }

    fn program(&mut self) {
        if self.write_enabled {
            if self.op == 1 {
                self.set_word(self.addr, self.shift);
            } else {
                self.fill(self.shift);
            }
        }
        self.finish();
    }

    fn fill(&mut self, value: u16) {
        for a in 0..WORDS {
            self.set_word(a, value);
        }
    }

    fn decode(&mut self) {
        let opcode = (self.shift >> 7) & 3;
        let addr = (self.shift & 0x7F) as u8;
        match opcode {
            0b10 => {
                self.addr = addr;
                self.shift = self.word(addr);
                self.count = 0;
                self.phase = Phase::ReadOut;
                // A dummy zero bit precedes the data.
                self.do_bit = false;
            }
            0b01 => self.begin_write(addr, 1),
            0b11 => {
                if self.write_enabled {
                    self.set_word(addr, 0xFFFF);
                }
                self.finish();
            }
            _ => match addr >> 5 {
                0b11 => {
                    self.write_enabled = true;
                    self.finish();
                }
                0b00 => {
                    self.write_enabled = false;
                    self.finish();
                }
                0b10 => {
                    if self.write_enabled {
                        self.fill(0xFFFF);
                    }
                    self.finish();
                }
                _ => self.begin_write(addr, 0),
            },
        }
    }

    fn begin_write(&mut self, addr: u8, op: u8) {
        self.addr = addr;
        self.op = op;
        self.shift = 0;
        self.count = 0;
        self.phase = Phase::WriteData;
        self.do_bit = false;
    }

    /// Serialises the state machine and contents.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bytes(&self.data);
        w.write_bool(self.clk);
        w.write_bool(self.do_bit);
        w.write_bool(self.write_enabled);
        w.write_u8(self.phase.to_u8());
        w.write_u16(self.shift);
        w.write_u8(self.count);
        w.write_u8(self.op);
        w.write_u8(self.addr);
    }

    /// Restores the state machine and contents.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        r.read_into(&mut self.data)?;
        self.clk = r.read_bool()?;
        self.do_bit = r.read_bool()?;
        self.write_enabled = r.read_bool()?;
        self.phase = Phase::from_u8(r.read_u8()?)?;
        self.shift = r.read_u16()?;
        self.count = r.read_u8()?.min(16);
        self.op = r.read_u8()? & 1;
        self.addr = r.read_u8()? % WORDS;
        Ok(())
    }
}
