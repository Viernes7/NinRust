//! HV counter latch and the external (level 2) interrupt used by light guns.

use super::Vdp;
use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl Vdp {
    /// A light gun saw the beam at `mclk_in_line` on the current line.
    ///
    /// With the latch enabled (register 0) the HV counter is latched. With it
    /// disabled the gun value is instead held for the rest of the line, so
    /// every HV read returns it until the next line starts (games such as
    /// Lethal Enforcers read the live counter from the level 2 handler).
    /// Raises the level 2 interrupt when `ext_enabled` (port TH interrupt) and register
    /// 11 bit 3 are both set.
    pub fn light_gun_hit(&mut self, mclk_in_line: u32, ext_enabled: bool) {
        if self.regs.hv_latch_enabled() {
            self.hv_latched = Some(self.live_hv(mclk_in_line));
        } else {
            self.gun_hv = Some(self.live_hv(mclk_in_line));
        }
        if ext_enabled && self.regs.ext_int_enabled() {
            self.ext_irq = true;
        }
    }

    /// Value held by the HV latch, if any.
    pub fn latched_hv(&self) -> Option<u16> {
        self.hv_latched
    }

    /// Drops the latch when the enable bit is cleared (after a register write).
    pub(crate) fn refresh_hv_latch(&mut self) {
        if !self.regs.hv_latch_enabled() {
            self.hv_latched = None;
        }
    }

    /// Serialises the fields added in state version 2.
    pub fn save_gun_state(&self, w: &mut StateWriter) {
        w.write_bool(self.hv_latched.is_some());
        w.write_u16(self.hv_latched.unwrap_or(0));
        w.write_bool(self.ext_irq);
    }

    /// Restores the fields added in state version 2.
    pub fn load_gun_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let some = r.read_bool()?;
        let v = r.read_u16()?;
        self.hv_latched = some.then_some(v);
        self.ext_irq = r.read_bool()?;
        Ok(())
    }
}
