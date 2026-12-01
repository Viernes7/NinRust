//! Save-state support for [`CpuIo`].

use super::CpuIo;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl CpuIo {
    /// Serializes the I/O registers.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bytes(&[
            self.nmitimen,
            self.wrio,
            self.wrmpya,
            self.mdmaen,
            self.hdmaen,
            self.memsel,
            self.shift[0],
            self.shift[1],
        ]);
        for v in [self.wrdiv, self.htime, self.vtime, self.rddiv, self.rdmpy] {
            w.write_u16(v);
        }
        for v in [self.joypads, self.auto_joy, self.latched].concat() {
            w.write_u16(v);
        }
        for f in [
            self.rdnmi,
            self.timeup,
            self.irq_fired_line,
            self.nmi_edge,
            self.vblank,
            self.hblank,
            self.hv_latch_request,
            self.strobe,
        ] {
            w.write_bool(f);
        }
        w.write_u32(self.auto_busy);
    }

    /// Restores the I/O registers.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let b = r.read_bytes(8)?;
        self.nmitimen = b[0];
        self.wrio = b[1];
        self.wrmpya = b[2];
        self.mdmaen = b[3];
        self.hdmaen = b[4];
        self.memsel = b[5] & 1;
        self.shift = [b[6].min(16), b[7].min(16)];
        self.wrdiv = r.read_u16()?;
        self.htime = r.read_u16()? & 0x1FF;
        self.vtime = r.read_u16()? & 0x1FF;
        self.rddiv = r.read_u16()?;
        self.rdmpy = r.read_u16()?;
        for i in 0..2 {
            self.joypads[i] = r.read_u16()?;
        }
        for i in 0..2 {
            self.auto_joy[i] = r.read_u16()?;
        }
        for i in 0..2 {
            self.latched[i] = r.read_u16()?;
        }
        self.rdnmi = r.read_bool()?;
        self.timeup = r.read_bool()?;
        self.irq_fired_line = r.read_bool()?;
        self.nmi_edge = r.read_bool()?;
        self.vblank = r.read_bool()?;
        self.hblank = r.read_bool()?;
        self.hv_latch_request = r.read_bool()?;
        self.strobe = r.read_bool()?;
        self.auto_busy = r.read_u32()?;
        Ok(())
    }
}
