//! Register writes of the YM2612.

use super::Ym2612;

/// Maps the register slot (offset / 4) to the logical operator index (S1, S3, S2, S4 order).
const SLOT_TO_OP: [usize; 4] = [0, 2, 1, 3];

impl Ym2612 {
    /// Dispatches a write to register `reg` of part `part` (0 or 1).
    pub(super) fn write_register(&mut self, part: usize, reg: u8, value: u8) {
        match reg {
            0x22 if part == 0 => self.lfo.write(value),
            0x24 if part == 0 => self.timers.set_a_high(value),
            0x25 if part == 0 => self.timers.set_a_low(value),
            0x26 if part == 0 => self.timers.set_b(value),
            0x27 if part == 0 => {
                self.timers.control(value);
                self.ch3_mode = value >> 6;
            }
            0x28 if part == 0 => self.write_key(value),
            0x2A if part == 0 => self.dac_value = value,
            0x2B if part == 0 => self.dac_enable = value & 0x80 != 0,
            0x30..=0x9F => self.write_operator(part, reg, value),
            0xA0..=0xBF => self.write_channel(part, reg, value),
            _ => {}
        }
    }

    fn write_key(&mut self, value: u8) {
        let sel = usize::from(value & 7);
        if sel & 3 == 3 {
            return;
        }
        let ch = (sel & 3) + if sel & 4 != 0 { 3 } else { 0 };
        for op in 0..4 {
            let on = value & (0x10 << op) != 0;
            self.channels[ch].ops[op].key_req = on;
            self.channels[ch].ops[op].set_key(on);
        }
    }

    fn write_operator(&mut self, part: usize, reg: u8, value: u8) {
        let ch = usize::from(reg & 3);
        if ch == 3 {
            return;
        }
        let op = SLOT_TO_OP[usize::from((reg >> 2) & 3)];
        let r = &mut self.channels[ch + part * 3].ops[op].regs;
        match reg >> 4 {
            3 => {
                r.dt = (value >> 4) & 7;
                r.mul = value & 15;
            }
            4 => r.tl = value & 0x7F,
            5 => {
                r.rs = value >> 6;
                r.ar = value & 31;
            }
            6 => {
                r.am = value & 0x80 != 0;
                r.d1r = value & 31;
            }
            7 => r.d2r = value & 31,
            8 => {
                r.sl = value >> 4;
                r.rr = value & 15;
            }
            _ => r.ssg = value & 15,
        }
    }

    fn write_channel(&mut self, part: usize, reg: u8, value: u8) {
        let sub = usize::from(reg & 3);
        match reg & 0xFC {
            0xA0 if sub < 3 => {
                let fnum = (u16::from(self.freq_latch & 7) << 8) | u16::from(value);
                let block = (self.freq_latch >> 3) & 7;
                let c = &mut self.channels[sub + part * 3];
                c.fnum = fnum;
                c.block = block;
            }
            0xA4 => self.freq_latch = value,
            // Channel 3 special-mode frequencies: $A8 = S3, $A9 = S1, $AA = S2.
            0xA8 if part == 0 && sub < 3 => {
                let op = [2, 0, 1][sub];
                let c = &mut self.channels[2];
                c.op_fnum[op] = (u16::from(self.freq_latch & 7) << 8) | u16::from(value);
                c.op_block[op] = (self.freq_latch >> 3) & 7;
            }
            0xAC if part == 0 => self.freq_latch = value, // special-mode high bytes
            0xB0 if sub < 3 => {
                let c = &mut self.channels[sub + part * 3];
                c.feedback = (value >> 3) & 7;
                c.algorithm = value & 7;
            }
            0xB4 if sub < 3 => {
                let c = &mut self.channels[sub + part * 3];
                c.pan_left = value & 0x80 != 0;
                c.pan_right = value & 0x40 != 0;
                c.ams = (value >> 4) & 3;
                c.pms = value & 7;
            }
            _ => {}
        }
    }
}
