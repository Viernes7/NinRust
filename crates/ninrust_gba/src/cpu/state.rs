//! Save-state serialisation.

use super::Cpu;
use super::bus::Access;
use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl Cpu {
    /// Serialise every register bank, the PSRs and the pipeline.
    pub fn save_state(&self, w: &mut StateWriter) {
        for v in self
            .regs
            .iter()
            .chain(&self.spsr)
            .chain(&self.bank13)
            .chain(&self.bank14)
            .chain(&self.alt_r8_12)
            .chain(&self.pipe)
        {
            w.write_u32(*v);
        }
        w.write_u32(self.cpsr);
        w.write_bool(self.pipeline_valid);
        w.write_bool(self.next_fetch == Access::Seq);
    }

    /// Restore the state written by [`Cpu::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let mut c = self.clone();
        for v in c
            .regs
            .iter_mut()
            .chain(&mut c.spsr)
            .chain(&mut c.bank13)
            .chain(&mut c.bank14)
            .chain(&mut c.alt_r8_12)
            .chain(&mut c.pipe)
        {
            *v = r.read_u32()?;
        }
        c.cpsr = r.read_u32()?;
        c.pipeline_valid = r.read_bool()?;
        c.next_fetch = if r.read_bool()? {
            Access::Seq
        } else {
            Access::NonSeq
        };
        *self = c;
        Ok(())
    }
}
