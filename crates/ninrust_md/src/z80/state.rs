//! Save-state serialisation.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::Z80;

impl Z80 {
    /// Serialises the CPU state.
    pub fn save_state(&self, w: &mut StateWriter) {
        let r = &self.regs;
        w.write_bytes(&[r.a, r.f, r.b, r.c, r.d, r.e, r.h, r.l]);
        for v in [r.af2, r.bc2, r.de2, r.hl2, r.ix, r.iy, r.sp, r.pc, r.wz] {
            w.write_u16(v);
        }
        w.write_bytes(&[r.i, r.r, r.im, self.pfx, self.q, self.prev_q]);
        for v in [r.iff1, r.iff2, r.halted, r.ei_delay, self.nmi_pending] {
            w.write_bool(v);
        }
    }

    /// Restores the CPU state written by [`Z80::save_state`].
    pub fn load_state(&mut self, rd: &mut StateReader) -> CoreResult<()> {
        let mut b = [0u8; 8];
        rd.read_into(&mut b)?;
        let r = &mut self.regs;
        [r.a, r.f, r.b, r.c, r.d, r.e, r.h, r.l] = b;
        r.af2 = rd.read_u16()?;
        r.bc2 = rd.read_u16()?;
        r.de2 = rd.read_u16()?;
        r.hl2 = rd.read_u16()?;
        r.ix = rd.read_u16()?;
        r.iy = rd.read_u16()?;
        r.sp = rd.read_u16()?;
        r.pc = rd.read_u16()?;
        r.wz = rd.read_u16()?;
        let mut c = [0u8; 6];
        rd.read_into(&mut c)?;
        r.i = c[0];
        r.r = c[1];
        r.im = c[2].min(2);
        self.pfx = c[3];
        self.q = c[4];
        self.prev_q = c[5];
        r.iff1 = rd.read_bool()?;
        r.iff2 = rd.read_bool()?;
        r.halted = rd.read_bool()?;
        r.ei_delay = rd.read_bool()?;
        self.nmi_pending = rd.read_bool()?;
        Ok(())
    }
}
