//! YM2612 (OPN2) FM synthesiser: 6 channels x 4 operators, LFO, timers and DAC.
//!
//! One stereo sample is produced every 144 cycles of the 68000 (MCLK/1008).
//! All arithmetic is integer; the sine and exponential ROMs are constant tables.

mod channel;
mod envelope;
mod lfo;
mod operator;
mod phase;
mod registers;
mod state;
mod tables;
mod timers;

#[cfg(test)]
mod tests_synth;
#[cfg(test)]
mod tests_timers;

use channel::Channel;
use lfo::Lfo;
use timers::Timers;

/// 68000 cycles per YM2612 sample.
pub const CYCLES_PER_SAMPLE: u32 = 144;
/// 68000 cycles the busy flag stays set after a data write.
const BUSY_CYCLES: u32 = 32;

/// The YM2612 sound chip.
#[derive(Clone, Debug)]
pub struct Ym2612 {
    addr: [u8; 2],
    channels: [Channel; 6],
    lfo: Lfo,
    timers: Timers,
    dac_value: u8,
    dac_enable: bool,
    ch3_mode: u8,
    freq_latch: u8,
    eg_cnt: u32,
    eg_sub: u8,
    csm_active: bool,
    busy: u32,
    cycles: u32,
    out: Vec<i32>,
}

impl Default for Ym2612 {
    fn default() -> Self {
        Self::new()
    }
}

impl Ym2612 {
    /// Creates a chip in its power-on state.
    pub fn new() -> Self {
        Self {
            addr: [0; 2],
            channels: std::array::from_fn(|_| Channel::new()),
            lfo: Lfo::default(),
            timers: Timers::default(),
            dac_value: 0x80,
            dac_enable: false,
            ch3_mode: 0,
            freq_latch: 0,
            eg_cnt: 0,
            eg_sub: 0,
            csm_active: false,
            busy: 0,
            cycles: 0,
            out: Vec::new(),
        }
    }

    /// Resets the chip (pending output samples are discarded).
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Writes a port: 0 = address I, 1 = data I, 2 = address II, 3 = data II.
    pub fn write(&mut self, port: u8, value: u8) {
        let part = usize::from((port >> 1) & 1);
        if port & 1 == 0 {
            self.addr[part] = value;
        } else {
            let reg = self.addr[part];
            self.write_register(part, reg, value);
            self.busy = BUSY_CYCLES;
        }
    }

    /// Status byte: bit 7 busy, bit 1 timer B flag, bit 0 timer A flag.
    pub fn read_status(&self) -> u8 {
        (u8::from(self.busy > 0) << 7)
            | (u8::from(self.timers.flag_b) << 1)
            | u8::from(self.timers.flag_a)
    }

    /// Runs the chip for `m68k_cycles` 68000 cycles, producing samples.
    pub fn clock(&mut self, m68k_cycles: u32) {
        self.busy = self.busy.saturating_sub(m68k_cycles);
        self.cycles += m68k_cycles;
        while self.cycles >= CYCLES_PER_SAMPLE {
            self.cycles -= CYCLES_PER_SAMPLE;
            self.generate_sample();
        }
    }

    /// Moves the interleaved stereo samples produced so far into `out`.
    pub fn drain(&mut self, out: &mut Vec<i32>) {
        out.append(&mut self.out);
    }

    fn generate_sample(&mut self) {
        if self.csm_active {
            self.csm_active = false;
            for op in &mut self.channels[2].ops {
                let req = op.key_req;
                op.set_key(req);
            }
        }
        self.lfo.tick();
        self.eg_sub += 1;
        if self.eg_sub == 3 {
            self.eg_sub = 0;
            self.eg_cnt = self.eg_cnt.wrapping_add(1);
            let special = self.ch3_mode != 0;
            for (i, ch) in self.channels.iter_mut().enumerate() {
                ch.tick_envelopes(self.eg_cnt, special && i == 2);
            }
        }
        if self.timers.tick() && self.ch3_mode == 2 {
            self.csm_active = true;
            for op in &mut self.channels[2].ops {
                op.set_key(true);
            }
        }
        let (am, pm) = (self.lfo.am(), self.lfo.pm());
        let (mut left, mut right) = (0i32, 0i32);
        for i in 0..6 {
            let special = self.ch3_mode != 0 && i == 2;
            let mut v = self.channels[i].render(special, am, pm);
            if i == 5 && self.dac_enable {
                v = (i32::from(self.dac_value) - 128) << 6;
            }
            // 9-bit DAC resolution.
            let v = (v.clamp(-8192, 8191) >> 5) << 5;
            if self.channels[i].pan_left {
                left += v;
            }
            if self.channels[i].pan_right {
                right += v;
            }
        }
        self.out.push(left.clamp(-32768, 32767));
        self.out.push(right.clamp(-32768, 32767));
    }
}
