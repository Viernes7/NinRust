//! Serial port without a link partner (incoming bits are always 1).

use ninrust_core::{CoreResult, StateReader, StateWriter};

/// M-cycles per transferred bit (8192 Hz).
const CYCLES_PER_BIT: u16 = 128;

/// Serial transfer unit (registers 0xFF01–0xFF02).
#[derive(Debug, Clone, Default)]
pub struct Serial {
    sb: u8,
    sc: u8,
    active: bool,
    cycles: u16,
    bits_done: u8,
    tx: u8,
    output: Vec<u8>,
}

impl Serial {
    /// Creates an idle serial port.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads SB (0xFF01) or SC (0xFF02).
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF01 => self.sb,
            0xFF02 => self.sc | 0x7E,
            _ => 0xFF,
        }
    }

    /// Writes SB (0xFF01) or SC (0xFF02).
    pub fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0xFF01 => self.sb = value,
            0xFF02 => {
                self.sc = value & 0x81;
                if value & 0x81 == 0x81 {
                    self.active = true;
                    self.cycles = 0;
                    self.bits_done = 0;
                    self.tx = self.sb;
                } else {
                    // External clock never completes; clearing bit 7 aborts.
                    self.active = false;
                }
            }
            _ => {}
        }
    }

    /// Advances one M-cycle; returns `true` when the SERIAL interrupt fires.
    pub fn tick(&mut self) -> bool {
        if !self.active {
            return false;
        }
        self.cycles = self.cycles.wrapping_add(1);
        if self.cycles < CYCLES_PER_BIT {
            return false;
        }
        self.cycles = 0;
        self.sb = (self.sb << 1) | 1;
        self.bits_done += 1;
        if self.bits_done < 8 {
            return false;
        }
        self.active = false;
        self.sc &= 0x7F;
        self.output.push(self.tx);
        true
    }

    /// Moves all transmitted bytes into `out`.
    pub fn drain_output(&mut self, out: &mut Vec<u8>) {
        out.append(&mut self.output);
    }

    /// Serializes the serial state (pending output is not saved).
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.sb);
        w.write_u8(self.sc);
        w.write_bool(self.active);
        w.write_u16(self.cycles);
        w.write_u8(self.bits_done);
        w.write_u8(self.tx);
    }

    /// Restores the serial state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.sb = r.read_u8()?;
        self.sc = r.read_u8()? & 0x81;
        self.active = r.read_bool()?;
        self.cycles = r.read_u16()?;
        self.bits_done = r.read_u8()?;
        self.tx = r.read_u8()?;
        self.output.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_completes_after_1024_m_cycles() {
        let mut s = Serial::new();
        s.write(0xFF01, b'A');
        s.write(0xFF02, 0x81);
        for _ in 0..1023 {
            assert!(!s.tick());
        }
        assert!(s.tick());
        assert_eq!(s.read(0xFF01), 0xFF);
        assert_eq!(s.read(0xFF02) & 0x80, 0);
        let mut out = Vec::new();
        s.drain_output(&mut out);
        assert_eq!(out, vec![b'A']);
        assert!(!s.tick());
    }

    #[test]
    fn external_clock_never_completes() {
        let mut s = Serial::new();
        s.write(0xFF02, 0x80);
        for _ in 0..5000 {
            assert!(!s.tick());
        }
        assert_eq!(s.read(0xFF02), 0xFE);
    }
}
