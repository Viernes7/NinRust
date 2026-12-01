//! Save-state support for the CPU.

use super::regs::{Cpu, Regs};
use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl Cpu {
    /// Serialises registers and the WAI/STP state.
    pub fn save_state(&self, w: &mut StateWriter) {
        let r = &self.r;
        for v in [r.a, r.x, r.y, r.s, r.d, r.pc] {
            w.write_u16(v);
        }
        w.write_u8(r.db);
        w.write_u8(r.pb);
        w.write_u8(r.p);
        w.write_bool(r.e);
        w.write_bool(self.waiting);
        w.write_bool(self.stopped);
    }

    /// Restores the state written by [`Cpu::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let a = r.read_u16()?;
        let x = r.read_u16()?;
        let y = r.read_u16()?;
        let s = r.read_u16()?;
        let d = r.read_u16()?;
        let pc = r.read_u16()?;
        let db = r.read_u8()?;
        let pb = r.read_u8()?;
        let p = r.read_u8()?;
        let e = r.read_bool()?;
        self.r = Regs {
            a,
            x,
            y,
            s,
            d,
            db,
            pb,
            pc,
            p,
            e,
        };
        self.waiting = r.read_bool()?;
        self.stopped = r.read_bool()?;
        Ok(())
    }
}
