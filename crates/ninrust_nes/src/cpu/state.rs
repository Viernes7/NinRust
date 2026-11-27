//! CPU save states.

use super::{Cpu, Pending, Registers};
use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

impl Cpu {
    /// Writes all CPU state.
    pub fn save_state(&self, w: &mut StateWriter) {
        let r = &self.regs;
        for v in [r.a, r.x, r.y, r.sp] {
            w.write_u8(v);
        }
        w.write_u16(r.pc);
        w.write_u8(r.p);
        w.write_u64(self.cycles);
        w.write_bool(self.jammed);
        w.write_u8(match self.pending {
            None => 0,
            Some(Pending::Nmi) => 1,
            Some(Pending::Irq) => 2,
        });
    }

    /// Restores CPU state written by [`Cpu::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let a = r.read_u8()?;
        let x = r.read_u8()?;
        let y = r.read_u8()?;
        let sp = r.read_u8()?;
        let pc = r.read_u16()?;
        let p = (r.read_u8()? & !super::FLAG_B) | super::FLAG_U;
        let cycles = r.read_u64()?;
        let jammed = r.read_bool()?;
        let pending = match r.read_u8()? {
            0 => None,
            1 => Some(Pending::Nmi),
            2 => Some(Pending::Irq),
            v => {
                return Err(CoreError::StateCorrupted(format!(
                    "invalid CPU pending interrupt {v}"
                )));
            }
        };
        self.regs = Registers { a, x, y, sp, pc, p };
        self.cycles = cycles;
        self.jammed = jammed;
        self.pending = pending;
        Ok(())
    }
}
