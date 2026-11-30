//! Envelope generator (ADSR with key scaling and SSG-EG).

use super::operator::{EgState, Operator};

/// Increment patterns for rates whose step happens at most once per tick.
const PATTERN: [[u8; 8]; 4] = [
    [0, 1, 0, 1, 0, 1, 0, 1],
    [0, 1, 0, 1, 1, 1, 0, 1],
    [0, 1, 1, 1, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 1],
];

/// Extra increment bits for rates 48 and above.
const FAST: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 1, 0, 0, 0, 1],
    [0, 1, 0, 1, 0, 1, 0, 1],
    [0, 1, 1, 1, 0, 1, 1, 1],
];

/// Effective rate (0..=63) from a 5-bit rate and the key-scale value.
fn effective_rate(rate: u8, ks: u32) -> u32 {
    if rate == 0 {
        0
    } else {
        (u32::from(rate) * 2 + ks).min(63)
    }
}

/// Envelope increment for an effective rate at global envelope tick `cnt`.
fn increment(rate: u32, cnt: u32) -> u32 {
    if rate == 0 {
        return 0;
    }
    let hi = rate >> 2;
    let lo = (rate & 3) as usize;
    if hi < 12 {
        let shift = 11 - hi;
        if cnt & ((1 << shift) - 1) != 0 {
            return 0;
        }
        u32::from(PATTERN[lo][((cnt >> shift) & 7) as usize])
    } else {
        (1 + u32::from(FAST[lo][(cnt & 7) as usize])) << (hi - 12)
    }
}

impl Operator {
    /// Sustain level in envelope units.
    fn sustain_level(&self) -> u16 {
        let sl = u16::from(self.regs.sl);
        if sl == 15 { 0x3E0 } else { sl << 5 }
    }

    /// Runs one envelope tick (every third sample). `kc` is the 5-bit key code.
    pub(super) fn tick_envelope(&mut self, cnt: u32, kc: u8) {
        let ks = u32::from(kc >> (3 - (self.regs.rs & 3)));
        let ssg = self.regs.ssg & 8 != 0;
        let mul = if ssg { 4 } else { 1 };
        match self.state {
            EgState::Attack => {
                let rate = effective_rate(self.regs.ar, ks);
                if rate >= 62 {
                    self.env = 0;
                } else {
                    let inc = increment(rate, cnt);
                    if inc > 0 {
                        let step = ((u32::from(self.env) * inc) >> 4).max(1);
                        self.env = self.env.saturating_sub(step as u16);
                    }
                }
                if self.env == 0 {
                    self.state = EgState::Decay1;
                }
            }
            EgState::Decay1 => {
                let inc = increment(effective_rate(self.regs.d1r, ks), cnt) * mul;
                self.env = (u32::from(self.env) + inc).min(1023) as u16;
                if self.env >= self.sustain_level() {
                    self.state = EgState::Decay2;
                }
            }
            EgState::Decay2 => {
                let inc = increment(effective_rate(self.regs.d2r, ks), cnt) * mul;
                self.env = (u32::from(self.env) + inc).min(1023) as u16;
            }
            EgState::Release => {
                let rate = (u32::from(self.regs.rr) * 2 + 1 + ks).min(63);
                let inc = increment(rate, cnt) * mul;
                self.env = (u32::from(self.env) + inc).min(1023) as u16;
            }
        }
        if ssg && self.state != EgState::Release && self.env >= 0x200 {
            self.ssg_boundary();
        }
    }

    /// Handles the envelope reaching the SSG-EG boundary.
    fn ssg_boundary(&mut self) {
        let hold = self.regs.ssg & 1 != 0;
        let alternate = self.regs.ssg & 2 != 0;
        if hold {
            self.env = 0x200;
            if !self.ssg_held {
                self.ssg_held = true;
                if alternate {
                    self.ssg_inv = !self.ssg_inv;
                }
            }
        } else {
            if alternate {
                self.ssg_inv = !self.ssg_inv;
            } else {
                self.phase = 0;
            }
            self.env = 0;
            self.state = EgState::Decay1;
        }
    }
}
