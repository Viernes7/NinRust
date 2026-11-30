//! A channel of four operators with the eight connection algorithms.

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::operator::Operator;
use super::phase::{key_code, phase_inc};
use super::tables::AMS_SHIFT;

/// One FM channel.
#[derive(Clone, Debug)]
pub struct Channel {
    pub(super) ops: [Operator; 4],
    pub(super) fnum: u16,
    pub(super) block: u8,
    /// Per-operator frequency for operators 1..=3 in channel-3 special mode.
    pub(super) op_fnum: [u16; 3],
    pub(super) op_block: [u8; 3],
    pub(super) feedback: u8,
    pub(super) algorithm: u8,
    pub(super) pan_left: bool,
    pub(super) pan_right: bool,
    pub(super) ams: u8,
    pub(super) pms: u8,
    prev: [i32; 2],
}

impl Channel {
    pub(super) fn new() -> Self {
        Self {
            ops: std::array::from_fn(|_| Operator::new()),
            fnum: 0,
            block: 0,
            op_fnum: [0; 3],
            op_block: [0; 3],
            feedback: 0,
            algorithm: 0,
            pan_left: true,
            pan_right: true,
            ams: 0,
            pms: 0,
            prev: [0; 2],
        }
    }

    fn op_freq(&self, op: usize, special: bool) -> (u16, u8) {
        if special && op < 3 {
            (self.op_fnum[op], self.op_block[op])
        } else {
            (self.fnum, self.block)
        }
    }

    /// Runs one envelope tick on all operators.
    pub(super) fn tick_envelopes(&mut self, cnt: u32, special: bool) {
        for op in 0..4 {
            let (fnum, block) = self.op_freq(op, special);
            self.ops[op].tick_envelope(cnt, key_code(fnum, block));
        }
    }

    /// Produces one signed 14-bit output sample and advances all phases.
    pub(super) fn render(&mut self, special: bool, lfo_am: u32, lfo_pm: i32) -> i32 {
        let mut incs = [0u32; 4];
        let mut ams = [0u32; 4];
        for op in 0..4 {
            let (fnum, block) = self.op_freq(op, special);
            let r = self.ops[op].regs;
            incs[op] = phase_inc(fnum, block, self.pms, lfo_pm, r.dt, r.mul);
            if r.am && self.ams != 0 {
                ams[op] = lfo_am >> AMS_SHIFT[usize::from(self.ams & 3)];
            }
        }
        let fb = if self.feedback == 0 {
            0
        } else {
            (self.prev[0] + self.prev[1]) >> (10 - u32::from(self.feedback))
        };
        let o0 = self.ops[0].output(fb, ams[0]);
        self.prev = [o0, self.prev[0]];
        let out = match self.algorithm & 7 {
            0 => {
                let o1 = self.ops[1].output(o0 >> 2, ams[1]);
                let o2 = self.ops[2].output(o1 >> 2, ams[2]);
                self.ops[3].output(o2 >> 2, ams[3])
            }
            1 => {
                let o1 = self.ops[1].output(0, ams[1]);
                let o2 = self.ops[2].output((o0 + o1) >> 2, ams[2]);
                self.ops[3].output(o2 >> 2, ams[3])
            }
            2 => {
                let o1 = self.ops[1].output(0, ams[1]);
                let o2 = self.ops[2].output(o1 >> 2, ams[2]);
                self.ops[3].output((o0 + o2) >> 2, ams[3])
            }
            3 => {
                let o1 = self.ops[1].output(o0 >> 2, ams[1]);
                let o2 = self.ops[2].output(0, ams[2]);
                self.ops[3].output((o1 + o2) >> 2, ams[3])
            }
            4 => {
                let o1 = self.ops[1].output(o0 >> 2, ams[1]);
                let o2 = self.ops[2].output(0, ams[2]);
                o1 + self.ops[3].output(o2 >> 2, ams[3])
            }
            5 => {
                let m = o0 >> 2;
                self.ops[1].output(m, ams[1])
                    + self.ops[2].output(m, ams[2])
                    + self.ops[3].output(m, ams[3])
            }
            6 => {
                self.ops[1].output(o0 >> 2, ams[1])
                    + self.ops[2].output(0, ams[2])
                    + self.ops[3].output(0, ams[3])
            }
            _ => {
                o0 + self.ops[1].output(0, ams[1])
                    + self.ops[2].output(0, ams[2])
                    + self.ops[3].output(0, ams[3])
            }
        };
        for (op, inc) in self.ops.iter_mut().zip(incs) {
            op.advance(inc);
        }
        out.clamp(-8192, 8191)
    }

    pub(super) fn save_state(&self, w: &mut StateWriter) {
        for op in &self.ops {
            op.save_state(w);
        }
        w.write_u16(self.fnum);
        w.write_u8(self.block);
        for i in 0..3 {
            w.write_u16(self.op_fnum[i]);
            w.write_u8(self.op_block[i]);
        }
        w.write_u8(self.feedback);
        w.write_u8(self.algorithm);
        w.write_bool(self.pan_left);
        w.write_bool(self.pan_right);
        w.write_u8(self.ams);
        w.write_u8(self.pms);
        w.write_i32(self.prev[0]);
        w.write_i32(self.prev[1]);
    }

    pub(super) fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        for op in &mut self.ops {
            op.load_state(r)?;
        }
        self.fnum = r.read_u16()? & 0x7FF;
        self.block = r.read_u8()? & 7;
        for i in 0..3 {
            self.op_fnum[i] = r.read_u16()? & 0x7FF;
            self.op_block[i] = r.read_u8()? & 7;
        }
        self.feedback = r.read_u8()? & 7;
        self.algorithm = r.read_u8()? & 7;
        self.pan_left = r.read_bool()?;
        self.pan_right = r.read_bool()?;
        self.ams = r.read_u8()? & 3;
        self.pms = r.read_u8()? & 7;
        self.prev = [r.read_i32()?, r.read_i32()?];
        Ok(())
    }
}
