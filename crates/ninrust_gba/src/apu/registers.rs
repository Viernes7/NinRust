//! Sound register file (0x60..=0xA7): byte-level read/write dispatch.

use super::Apu;
use super::frame_seq::FrameSeq;

impl Apu {
    /// Reads a byte from the sound registers (`offset` from 0x04000000).
    pub fn read_io8(&self, offset: u32) -> u8 {
        let o = offset as usize;
        match o {
            0x60..=0x65 => self.ch1.read(o - 0x60),
            0x68 | 0x69 => self.ch2.read(o - 0x66),
            0x6C | 0x6D => self.ch2.read(o - 0x68),
            0x70..=0x75 => self.ch3.read(o - 0x70),
            0x78 | 0x79 => self.ch4.read(o - 0x78),
            0x7C | 0x7D => self.ch4.read(o - 0x7A),
            0x80 => self.cnt_l as u8 & 0x77,
            0x81 => (self.cnt_l >> 8) as u8,
            0x82 => self.cnt_h as u8 & 0x0F,
            0x83 => (self.cnt_h >> 8) as u8 & 0x77,
            0x84 => {
                u8::from(self.master) << 7
                    | u8::from(self.ch1.active())
                    | u8::from(self.ch2.active()) << 1
                    | u8::from(self.ch3.active()) << 2
                    | u8::from(self.ch4.active()) << 3
            }
            0x88 => self.bias as u8 & 0xFE,
            0x89 => (self.bias >> 8) as u8 & 0xC3,
            0x90..=0x9F => self.ch3.ram[self.ch3.play_bank() ^ 1][o - 0x90],
            _ => 0,
        }
    }

    /// Reads a halfword (little-endian composition of two byte reads).
    pub fn read_io16(&self, offset: u32) -> u16 {
        u16::from(self.read_io8(offset)) | u16::from(self.read_io8(offset + 1)) << 8
    }

    /// Writes a byte to the sound registers.
    pub fn write_io8(&mut self, offset: u32, v: u8) {
        let o = offset as usize;
        match o {
            0x84 => self.write_master(v),
            0x88 => self.bias = (self.bias & 0xFF00) | u16::from(v & 0xFE),
            0x89 => self.bias = (self.bias & 0xFF) | u16::from(v & 0xC3) << 8,
            0x82 => self.cnt_h = (self.cnt_h & 0xFF00) | u16::from(v & 0x0F),
            0x83 => {
                self.cnt_h = (self.cnt_h & 0xFF) | u16::from(v & 0x77) << 8;
                if v & 0x08 != 0 {
                    self.fifo_a.clear();
                }
                if v & 0x80 != 0 {
                    self.fifo_b.clear();
                }
            }
            0x90..=0x9F => {
                let bank = self.ch3.play_bank() ^ 1;
                self.ch3.ram[bank][o - 0x90] = v;
            }
            0xA0..=0xA3 => self.fifo_a.push(v),
            0xA4..=0xA7 => self.fifo_b.push(v),
            // PSG registers are read-only while the master switch is off.
            _ if !self.master => {}
            0x60..=0x65 => self.ch1.write(o - 0x60, v),
            0x68 | 0x69 => self.ch2.write(o - 0x66, v),
            0x6C | 0x6D => self.ch2.write(o - 0x68, v),
            0x70..=0x75 => self.ch3.write(o - 0x70, v),
            0x78 | 0x79 => self.ch4.write(o - 0x78, v),
            0x7C | 0x7D => self.ch4.write(o - 0x7A, v),
            0x80 => self.cnt_l = (self.cnt_l & 0xFF00) | u16::from(v & 0x77),
            0x81 => self.cnt_l = (self.cnt_l & 0xFF) | u16::from(v) << 8,
            _ => {}
        }
    }

    fn write_master(&mut self, v: u8) {
        let on = v & 0x80 != 0;
        if on && !self.master {
            self.frame = FrameSeq::new();
        } else if !on && self.master {
            self.ch1.reset();
            self.ch2.reset();
            self.ch3.reset();
            self.ch4.reset();
            self.cnt_l = 0;
        }
        self.master = on;
    }

    /// Writes a halfword as two little-endian byte writes.
    pub fn write_io16(&mut self, offset: u32, v: u16) {
        self.write_io8(offset, v as u8);
        self.write_io8(offset + 1, (v >> 8) as u8);
    }

    /// Writes a word as four little-endian byte writes (FIFO bytes are queued in order).
    pub fn write_io32(&mut self, offset: u32, v: u32) {
        self.write_io16(offset, v as u16);
        self.write_io16(offset + 2, (v >> 16) as u16);
    }
}
