//! Save-state serialisation of the DSP.

use super::Dsp;
use super::echo::Echo;
use super::voice::Voice;
use ninrust_core::{CoreResult, StateReader, StateWriter};

impl Voice {
    fn save(&self, w: &mut StateWriter) {
        w.write_i32(self.env);
        w.write_u8(self.mode);
        w.write_u8(self.kon_delay);
        w.write_bool(self.active);
        w.write_u16(self.brr_addr);
        for s in self.block {
            w.write_i16(s);
        }
        w.write_u8(self.block_idx);
        w.write_u8(self.header);
        w.write_i32(self.p1);
        w.write_i32(self.p2);
        for s in self.win {
            w.write_i16(s);
        }
        w.write_u32(self.pos);
        w.write_i32(self.out);
    }

    fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.env = r.read_i32()?;
        self.mode = r.read_u8()?;
        self.kon_delay = r.read_u8()?;
        self.active = r.read_bool()?;
        self.brr_addr = r.read_u16()?;
        for s in &mut self.block {
            *s = r.read_i16()?;
        }
        self.block_idx = r.read_u8()?.min(16);
        self.header = r.read_u8()?;
        self.p1 = r.read_i32()?;
        self.p2 = r.read_i32()?;
        for s in &mut self.win {
            *s = r.read_i16()?;
        }
        self.pos = r.read_u32()?;
        self.out = r.read_i32()?;
        Ok(())
    }
}

impl Echo {
    fn save(&self, w: &mut StateWriter) {
        w.write_u16(self.pos);
        w.write_u16(self.len);
        for h in self.hist {
            w.write_i32(h[0]);
            w.write_i32(h[1]);
        }
        w.write_u8(self.head);
    }

    fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.pos = r.read_u16()?;
        self.len = r.read_u16()?;
        for h in &mut self.hist {
            h[0] = r.read_i32()?;
            h[1] = r.read_i32()?;
        }
        self.head = r.read_u8()? & 7;
        Ok(())
    }
}

impl Dsp {
    /// Saves the DSP state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bytes(&self.regs);
        w.write_u16(self.counter);
        w.write_u16(self.noise);
        w.write_u8(self.kon_latch);
        for v in &self.voices {
            v.save(w);
        }
        self.echo.save(w);
    }

    /// Loads the DSP state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        r.read_into(&mut self.regs)?;
        self.counter = r.read_u16()?;
        self.noise = r.read_u16()?;
        self.kon_latch = r.read_u8()?;
        for v in &mut self.voices {
            v.load(r)?;
        }
        self.echo.load(r)
    }
}
