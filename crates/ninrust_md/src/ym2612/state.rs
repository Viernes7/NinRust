//! Save-state support for the YM2612 (pending output samples are not saved).

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::Ym2612;

impl Ym2612 {
    /// Serialises the chip state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.addr[0]);
        w.write_u8(self.addr[1]);
        for ch in &self.channels {
            ch.save_state(w);
        }
        self.lfo.save_state(w);
        self.timers.save_state(w);
        w.write_u8(self.dac_value);
        w.write_bool(self.dac_enable);
        w.write_u8(self.ch3_mode);
        w.write_u8(self.freq_latch);
        w.write_u32(self.eg_cnt);
        w.write_u8(self.eg_sub);
        w.write_bool(self.csm_active);
        w.write_u32(self.busy);
        w.write_u32(self.cycles);
    }

    /// Restores the chip state; pending output samples are discarded.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.addr = [r.read_u8()?, r.read_u8()?];
        for ch in &mut self.channels {
            ch.load_state(r)?;
        }
        self.lfo.load_state(r)?;
        self.timers.load_state(r)?;
        self.dac_value = r.read_u8()?;
        self.dac_enable = r.read_bool()?;
        self.ch3_mode = r.read_u8()? & 3;
        self.freq_latch = r.read_u8()?;
        self.eg_cnt = r.read_u32()?;
        self.eg_sub = r.read_u8()?.min(2);
        self.csm_active = r.read_bool()?;
        self.busy = r.read_u32()?;
        self.cycles = r.read_u32()?.min(super::CYCLES_PER_SAMPLE - 1);
        self.out.clear();
        Ok(())
    }
}
