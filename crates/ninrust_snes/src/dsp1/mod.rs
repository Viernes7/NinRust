//! NEC uPD77C25 DSP-1 coprocessor, high-level emulation (F9.6).
//!
//! The chip is driven through a data register (DR) and a status register (SR). The CPU
//! writes an opcode byte, then the parameter words (16 bits, low byte first); the HLE then
//! computes the result at once and the CPU reads the result words (low byte first).
//!
//! Protocol notes:
//! - SR bit 7 (RQM) is always 1 in HLE; bit 6 (DRS) is 1 when the next byte transferred is
//!   the high byte of a word.
//! - While parameters are being received, every byte is data. While results are pending
//!   (raster rows aside, see below), a write starts a new command and drops the unread results (as the real chip does when
//!   its output is abandoned). Unknown opcodes are ignored.
//! - Raster (`0A`) keeps producing the next row's coefficients after each set is read. A
//!   write while a raster row is pending consumes one byte of that row; once the row is
//!   used up the chip waits for a command (Super Mario Kart flushes with eight writes).
//! - Reading with no result pending returns 0.
//! - Math is the project's own integer fixed point; results approximate the chip's.

mod cmds;
mod math;
mod proj;
mod table;
#[cfg(test)]
mod tests_dsp1;
#[cfg(test)]
mod tests_proj;

use ninrust_core::{CoreError, CoreResult, StateReader, StateWriter};
use table::{Cmd, lookup};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Command,
    Params,
    Output,
}

/// DSP-1 state.
pub struct Dsp1 {
    phase: Phase,
    op: u8,
    cmd: Option<Cmd>,
    n_in: u8,
    got: u8,
    /// Next byte of the current word is the high one.
    half: bool,
    low: u8,
    params: [i16; 8],
    out: [i16; 8],
    out_len: u16,
    out_idx: u16,
    raster_vs: i16,
    cam: proj::Camera,
    mats: [[i32; 9]; 3],
}

impl Default for Dsp1 {
    fn default() -> Self {
        Self {
            phase: Phase::Command,
            op: 0,
            cmd: None,
            n_in: 0,
            got: 0,
            half: false,
            low: 0,
            params: [0; 8],
            out: [0; 8],
            out_len: 0,
            out_idx: 0,
            raster_vs: 0,
            cam: proj::Camera::default(),
            mats: [[0; 9]; 3],
        }
    }
}

impl Dsp1 {
    /// Creates a DSP-1 in its power-on state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the DSP-1.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn execute(&mut self) {
        if let Some(cmd) = self.cmd {
            self.run(cmd);
            self.out_len = lookup(self.op).map_or(0, |t| t.2);
            self.out_idx = 0;
            self.half = false;
            self.phase = if self.out_len > 0 {
                Phase::Output
            } else {
                Phase::Command
            };
        }
    }

    /// Reads the data register.
    pub fn read_data(&mut self) -> u8 {
        if self.phase != Phase::Output {
            return 0;
        }
        let word = self.out.get(self.out_idx as usize).copied().unwrap_or(0) as u16;
        if !self.half {
            self.half = true;
            return word as u8;
        }
        self.half = false;
        self.out_idx += 1;
        if self.out_idx >= self.out_len {
            if self.cmd == Some(Cmd::Raster) {
                self.raster_vs = self.raster_vs.wrapping_add(1);
                self.raster_out();
                self.out_idx = 0;
            } else {
                self.phase = Phase::Command;
            }
        }
        (word >> 8) as u8
    }

    /// A write while a raster row is pending consumes one byte of that row instead of
    /// starting a command (the chip treats the access as the acknowledge of an output
    /// byte). The game flushes the row with eight writes; once the row is used up the
    /// chip waits for a command again.
    fn skip_raster_byte(&mut self) {
        if !self.half {
            self.half = true;
            return;
        }
        self.half = false;
        self.out_idx += 1;
        if self.out_idx >= self.out_len {
            self.phase = Phase::Command;
        }
    }

    /// Writes the data register.
    pub fn write_data(&mut self, value: u8) {
        match self.phase {
            Phase::Output if self.cmd == Some(Cmd::Raster) => self.skip_raster_byte(),
            Phase::Command | Phase::Output => {
                self.half = false;
                self.phase = Phase::Command;
                let Some((cmd, n_in, _)) = lookup(value) else {
                    return;
                };
                self.op = value;
                self.cmd = Some(cmd);
                self.n_in = n_in;
                self.got = 0;
                self.params = [0; 8];
                self.phase = Phase::Params;
            }
            Phase::Params => {
                if !self.half {
                    self.low = value;
                    self.half = true;
                    return;
                }
                self.half = false;
                self.params[self.got as usize] = i16::from_le_bytes([self.low, value]);
                self.got += 1;
                if self.got >= self.n_in {
                    self.execute();
                }
            }
        }
    }

    /// Reads the status register (bit 7 = request for master, bit 6 = high byte next).
    pub fn read_status(&self) -> u8 {
        let drs = self.phase != Phase::Command && self.half;
        0x80 | (u8::from(drs) << 6)
    }

    /// Saves the DSP-1 state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(match self.phase {
            Phase::Command => 0,
            Phase::Params => 1,
            Phase::Output => 2,
        });
        w.write_u8(self.op);
        w.write_u8(self.got);
        w.write_bool(self.half);
        w.write_u8(self.low);
        w.write_u16(self.out_idx);
        w.write_i16(self.raster_vs);
        for v in self.params.iter().chain(self.out.iter()) {
            w.write_i16(*v);
        }
        self.cam.save(w);
        for m in &self.mats {
            for v in m {
                w.write_i32(*v);
            }
        }
    }

    /// Loads the DSP-1 state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let phase = r.read_u8()?;
        let op = r.read_u8()?;
        let (cmd, n_in, out_len) = match lookup(op) {
            Some((c, n, o)) => (Some(c), n, o),
            None if phase == 0 => (None, 0, 0),
            None => return Err(CoreError::StateCorrupted("bad DSP-1 opcode".into())),
        };
        self.phase = match phase {
            0 => Phase::Command,
            1 => Phase::Params,
            2 => Phase::Output,
            _ => return Err(CoreError::StateCorrupted("bad DSP-1 phase".into())),
        };
        self.op = op;
        self.cmd = cmd;
        self.n_in = n_in;
        self.out_len = out_len;
        self.got = r.read_u8()?.min(7);
        self.half = r.read_bool()?;
        self.low = r.read_u8()?;
        self.out_idx = r.read_u16()?;
        self.raster_vs = r.read_i16()?;
        for v in self.params.iter_mut().chain(self.out.iter_mut()) {
            *v = r.read_i16()?;
        }
        self.cam.load(r)?;
        for m in &mut self.mats {
            for v in m.iter_mut() {
                *v = r.read_i32()?;
            }
        }
        Ok(())
    }
}
