//! Game Boy Advance APU: four legacy PSG channels, two Direct Sound FIFOs, mixer
//! and an integer resampler.
//!
//! Register offsets are relative to 0x04000000. The legacy channels run on the
//! 16.78 MHz clock; `step` splits work at frame-sequencer ticks and output-sample
//! instants so it stays O(1) per call for small cycle counts.

mod envelope;
mod fifo;
mod frame_seq;
mod length;
mod mixer;
mod noise;
mod registers;
mod resampler;
mod square;
mod state;
mod sweep;
mod timer;
mod wave;

#[cfg(test)]
mod tests_fifo;
#[cfg(test)]
mod tests_mix;
#[cfg(test)]
mod tests_psg;
#[cfg(test)]
mod tests_regs;

pub use resampler::CPU_CLOCK;

use fifo::Fifo;
use frame_seq::FrameSeq;
use mixer::MixInput;
use noise::Noise;
use resampler::Resampler;
use square::Square;
use wave::Wave;

/// Which Direct Sound FIFOs want a DMA refill after a timer overflow.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct FifoDma {
    /// FIFO A holds 16 bytes or fewer (DMA1 should refill it).
    pub a: bool,
    /// FIFO B holds 16 bytes or fewer (DMA2 should refill it).
    pub b: bool,
}

/// The GBA sound unit.
pub struct Apu {
    ch1: Square,
    ch2: Square,
    ch3: Wave,
    ch4: Noise,
    fifo_a: Fifo,
    fifo_b: Fifo,
    frame: FrameSeq,
    resampler: Resampler,
    /// SOUNDCNT_X bit 7.
    master: bool,
    cnt_l: u16,
    cnt_h: u16,
    bias: u16,
}

impl Apu {
    /// Creates an APU producing interleaved stereo at `sample_rate` Hz.
    pub fn new(sample_rate: u32) -> Self {
        Self {
            ch1: Square::new(true),
            ch2: Square::new(false),
            ch3: Wave::new(),
            ch4: Noise::new(),
            fifo_a: Fifo::new(),
            fifo_b: Fifo::new(),
            frame: FrameSeq::new(),
            resampler: Resampler::new(sample_rate),
            master: false,
            cnt_l: 0,
            cnt_h: 0,
            bias: 0x200,
        }
    }

    /// Output sample rate in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.resampler.rate()
    }

    /// Advances the APU by `cycles` CPU cycles.
    pub fn step(&mut self, mut cycles: u32) {
        while cycles > 0 {
            let chunk = cycles
                .min(self.frame.remaining())
                .min(self.resampler.cycles_until_frame());
            cycles -= chunk;
            if self.master {
                self.ch1.advance(chunk);
                self.ch2.advance(chunk);
                self.ch3.advance(chunk);
                self.ch4.advance(chunk);
                if let Some(s) = self.frame.advance(chunk) {
                    self.clock_frame(s);
                }
            }
            let due = self.resampler.advance(chunk);
            if due > 0 {
                let frame = self.mix();
                self.resampler.push(frame, due);
            }
        }
    }

    fn clock_frame(&mut self, step: u8) {
        if step & 1 == 0 {
            self.ch1.clock_length();
            self.ch2.clock_length();
            self.ch3.clock_length();
            self.ch4.clock_length();
        }
        if step == 2 || step == 6 {
            self.ch1.clock_sweep();
        }
        if step == 7 {
            self.ch1.clock_envelope();
            self.ch2.clock_envelope();
            self.ch4.clock_envelope();
        }
    }

    fn mix(&self) -> (i16, i16) {
        let (psg, fifo) = if self.master {
            (
                [
                    self.ch1.output(),
                    self.ch2.output(),
                    self.ch3.output(),
                    self.ch4.output(),
                ],
                [self.fifo_a.sample(), self.fifo_b.sample()],
            )
        } else {
            ([0; 4], [0; 2])
        };
        mixer::mix(&MixInput {
            psg,
            fifo,
            cnt_l: self.cnt_l,
            cnt_h: self.cnt_h,
            bias: self.bias,
        })
    }

    /// A timer (0 or 1) overflowed: FIFOs routed to it pop one sample. The result tells
    /// which FIFOs now hold 16 bytes or fewer and request a DMA refill.
    pub fn timer_overflow(&mut self, timer: usize) -> FifoDma {
        let mut req = FifoDma::default();
        if !self.master {
            return req;
        }
        if usize::from(self.cnt_h >> 10 & 1) == timer {
            req.a = self.fifo_a.pop();
        }
        if usize::from(self.cnt_h >> 14 & 1) == timer {
            req.b = self.fifo_b.pop();
        }
        req
    }

    /// Appends interleaved L,R samples to `out` and clears the internal buffer.
    pub fn drain_samples(&mut self, out: &mut Vec<i16>) {
        self.resampler.drain(out);
    }
}
