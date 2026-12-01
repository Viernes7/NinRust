//! Sony S-DSP: eight BRR voices, envelopes, echo and noise (F9.3).
//!
//! Sample-accurate model: one call to [`Dsp::sample`] produces one 32 kHz
//! stereo sample. Sample-internal ordering is simplified (not cycle exact).
//! Key-on takes effect after 5 silent samples. In the FIR, `C0` applies to
//! the oldest echo sample and `C7` to the newest.

mod brr;
mod echo;
mod envelope;
mod gauss;
mod state;
mod voice;

#[cfg(test)]
mod tests_brr;
#[cfg(test)]
mod tests_dsp;
#[cfg(test)]
mod tests_gauss;

use echo::Echo;
use envelope::{rate_hit, tick_counter};
use gauss::clamp16;
use voice::Voice;

/// S-DSP state.
pub struct Dsp {
    pub(crate) regs: [u8; 128],
    pub(crate) counter: u16,
    pub(crate) noise: u16,
    pub(crate) kon_latch: u8,
    pub(crate) voices: [Voice; 8],
    pub(crate) echo: Echo,
}

impl Default for Dsp {
    fn default() -> Self {
        Self::new()
    }
}

impl Dsp {
    /// Creates a DSP in its power-on state.
    pub fn new() -> Self {
        let mut d = Self {
            regs: [0; 128],
            counter: 0,
            noise: 0x4000,
            kon_latch: 0,
            voices: Default::default(),
            echo: Echo::default(),
        };
        d.regs[0x6C] = 0xE0;
        d
    }

    /// Resets the DSP.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Reads a DSP register (`$00-$7F`; `$80-$FF` mirror it).
    pub fn read(&self, reg: u8) -> u8 {
        self.regs[usize::from(reg & 0x7F)]
    }

    /// Writes a DSP register (writes to `$80-$FF` are ignored).
    pub fn write(&mut self, reg: u8, value: u8) {
        if reg >= 0x80 {
            return;
        }
        let r = usize::from(reg);
        if r == 0x7C {
            self.regs[r] = 0; // any write clears ENDX
            return;
        }
        self.regs[r] = value;
        if r == 0x4C {
            self.kon_latch |= value;
        }
    }

    /// Produces one 32 kHz stereo sample.
    pub fn sample(&mut self, aram: &mut [u8; 0x10000]) -> [i16; 2] {
        let flg = self.regs[0x6C];
        self.counter = tick_counter(self.counter);
        if rate_hit(self.counter, usize::from(flg & 31)) {
            let n = self.noise;
            self.noise = (((n << 13) ^ (n << 14)) & 0x4000) | (n >> 1);
        }
        let koff = self.regs[0x5C];
        let kon = std::mem::take(&mut self.kon_latch);
        for (i, v) in self.voices.iter_mut().enumerate() {
            let bit = 1u8 << i;
            if flg & 0x80 != 0 {
                v.key_off();
                v.env = 0;
            } else if koff & bit != 0 {
                v.key_off();
            }
            if kon & bit != 0 && flg & 0x80 == 0 {
                self.regs[0x7C] &= !bit;
                v.key_on();
            }
        }
        let mut sum = [0i32; 2];
        let mut echo_in = [0i32; 2];
        let mut prev_out = 0;
        let mut endx = self.regs[0x7C];
        for i in 0..8 {
            let out = self.voices[i].step(
                i,
                &self.regs,
                aram,
                self.counter,
                self.noise,
                prev_out,
                &mut endx,
            );
            prev_out = out;
            let b = i * 16;
            self.regs[b + 8] = (self.voices[i].env >> 4) as u8;
            self.regs[b + 9] = (out >> 8) as u8;
            let l = (out * i32::from(self.regs[b] as i8)) >> 7;
            let r = (out * i32::from(self.regs[b + 1] as i8)) >> 7;
            sum[0] = clamp16(sum[0] + l);
            sum[1] = clamp16(sum[1] + r);
            if self.regs[0x4D] & (1 << i) != 0 {
                echo_in[0] = clamp16(echo_in[0] + l);
                echo_in[1] = clamp16(echo_in[1] + r);
            }
        }
        self.regs[0x7C] = endx;
        let fir = self.echo.process(&self.regs, aram, echo_in);
        if flg & 0x40 != 0 {
            return [0, 0];
        }
        let mut res = [0i16; 2];
        for ch in 0..2 {
            let mvol = i32::from(self.regs[0x0C + 0x10 * ch] as i8);
            let evol = i32::from(self.regs[0x2C + 0x10 * ch] as i8);
            res[ch] = clamp16(((sum[ch] * mvol) >> 7) + ((fir[ch] * evol) >> 7)) as i16;
        }
        res
    }
}
