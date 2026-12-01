//! One S-DSP voice: BRR playback, pitch counter, interpolation, envelope.

use super::brr::{self, FLAG_END, FLAG_LOOP};
use super::envelope;
use super::gauss::interpolate;

/// Per-voice runtime state.
#[derive(Clone)]
pub(crate) struct Voice {
    pub env: i32,
    pub mode: u8,
    /// Key-on delay: a started voice is silent for 5 samples.
    pub kon_delay: u8,
    pub active: bool,
    pub brr_addr: u16,
    pub block: [i16; 16],
    pub block_idx: u8,
    pub header: u8,
    pub p1: i32,
    pub p2: i32,
    pub win: [i16; 4],
    pub pos: u32,
    /// Last output after the envelope (15-bit signed).
    pub out: i32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            env: 0,
            mode: envelope::RELEASE,
            kon_delay: 0,
            active: false,
            brr_addr: 0,
            block: [0; 16],
            block_idx: 16,
            header: 0,
            p1: 0,
            p2: 0,
            win: [0; 4],
            pos: 0,
            out: 0,
        }
    }
}

fn read16(aram: &[u8; 0x10000], addr: u16) -> u16 {
    u16::from(aram[usize::from(addr)]) | (u16::from(aram[usize::from(addr.wrapping_add(1))]) << 8)
}

impl Voice {
    /// Schedules a key-on (takes effect after 5 silent samples).
    pub fn key_on(&mut self) {
        self.kon_delay = 5;
    }

    /// Enters the release phase.
    pub fn key_off(&mut self) {
        self.mode = envelope::RELEASE;
    }

    /// Decodes the next BRR block; returns true when its end flag is set.
    fn fetch_block(&mut self, aram: &[u8; 0x10000], entry: u16) -> bool {
        if self.header & FLAG_END != 0 {
            if self.header & FLAG_LOOP != 0 {
                self.brr_addr = read16(aram, entry.wrapping_add(2));
            } else {
                self.active = false;
                self.env = 0;
                return false;
            }
        }
        let a = self.brr_addr;
        let header = aram[usize::from(a)];
        let mut data = [0u8; 8];
        for (i, d) in data.iter_mut().enumerate() {
            *d = aram[usize::from(a.wrapping_add(1 + i as u16))];
        }
        self.block = brr::decode_block(header, &data, &mut self.p1, &mut self.p2);
        self.block_idx = 0;
        self.header = header;
        self.brr_addr = a.wrapping_add(9);
        header & FLAG_END != 0
    }

    fn shift_in(&mut self, aram: &[u8; 0x10000], entry: u16, endx: &mut u8, bit: u8) {
        if self.block_idx >= 16 && self.fetch_block(aram, entry) {
            *endx |= bit;
        }
        if !self.active {
            return;
        }
        self.win.rotate_left(1);
        self.win[3] = self.block[usize::from(self.block_idx)];
        self.block_idx += 1;
    }

    /// Runs one 32 kHz step. `regs` is the full register file, `v` the voice
    /// index, `prev_out` the previous voice output (PMON) and `noise` the
    /// 15-bit noise register. Returns the post-envelope output.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        v: usize,
        regs: &[u8; 128],
        aram: &[u8; 0x10000],
        counter: u16,
        noise: u16,
        prev_out: i32,
        endx: &mut u8,
    ) -> i32 {
        let base = v * 16;
        let bit = 1u8 << v;
        let entry = (u16::from(regs[0x5D]) << 8).wrapping_add(u16::from(regs[base + 4]) << 2);
        if self.kon_delay > 0 {
            self.kon_delay -= 1;
            if self.kon_delay == 4 {
                *self = Self {
                    kon_delay: 4,
                    active: true,
                    mode: envelope::ATTACK,
                    ..Self::default()
                };
                self.brr_addr = read16(aram, entry);
            }
            self.out = 0;
            return 0;
        }
        if !self.active {
            self.out = 0;
            return 0;
        }
        let pitch = u32::from(regs[base + 2]) | (u32::from(regs[base + 3] & 0x3F) << 8);
        let sample = if regs[0x3D] & bit != 0 {
            i32::from(((noise << 1) as i16) >> 1)
        } else {
            interpolate(&self.win, ((self.pos >> 4) & 0xFF) as usize)
        };
        let out = (sample * self.env) >> 11;
        envelope::step(
            &mut self.env,
            &mut self.mode,
            regs[base + 5],
            regs[base + 6],
            regs[base + 7],
            counter,
        );
        let mut step = pitch;
        if v > 0 && regs[0x2D] & bit != 0 {
            let factor = (prev_out >> 5) + 0x400;
            step = (((pitch as i32) * factor) >> 10).clamp(0, 0x3FFF) as u32;
        }
        self.pos += step;
        while self.pos >= 0x1000 && self.active {
            self.pos -= 0x1000;
            self.shift_in(aram, entry, endx, bit);
        }
        self.out = out;
        out
    }
}
