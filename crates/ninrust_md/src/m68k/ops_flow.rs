//! Branches, jumps, subroutine calls and returns.

use super::sr::Sz;
use super::{Bus, M68k};

/// Total cycles of JMP by control addressing mode index.
const JMP_CYCLES: [u32; 7] = [8, 10, 14, 10, 12, 10, 14];
/// Total cycles of JSR by control addressing mode index.
const JSR_CYCLES: [u32; 7] = [16, 18, 22, 18, 20, 18, 22];

impl M68k {
    /// Bcc, BRA and BSR.
    pub(crate) fn op_bcc(&mut self, b: Bus, op: u16) {
        let cc = (op >> 8) & 15;
        let base = self.pc;
        let (disp, word) = if op & 0xFF == 0 {
            (self.fetch16(b) as i16 as i32 as u32, true)
        } else {
            (op as u8 as i8 as i32 as u32, false)
        };
        let target = base.wrapping_add(disp);
        if cc == 1 {
            let ret = self.pc;
            self.push32(b, ret);
            self.pc = target;
            self.cyc = 18;
        } else if self.cond(cc) {
            self.pc = target;
            self.cyc = 10;
        } else {
            self.cyc = if word { 12 } else { 8 };
        }
    }

    /// DBcc.
    pub(crate) fn op_dbcc(&mut self, b: Bus, op: u16) {
        let base = self.pc;
        let disp = self.fetch16(b) as i16 as i32 as u32;
        if self.cond((op >> 8) & 15) {
            self.cyc = 12;
            return;
        }
        let r = usize::from(op & 7);
        let w = (self.d[r] as u16).wrapping_sub(1);
        self.d[r] = (self.d[r] & 0xFFFF_0000) | u32::from(w);
        if w != 0xFFFF {
            self.pc = base.wrapping_add(disp);
            self.cyc = 10;
        } else {
            self.cyc = 14;
        }
    }

    /// Scc.
    pub(crate) fn op_scc(&mut self, b: Bus, op: u16) {
        let e = self.ea(b, (op >> 3) & 7, op & 7, Sz::B);
        let t = self.cond((op >> 8) & 15);
        if !Self::is_reg_or_imm(e) {
            self.read_ea(b, e, Sz::B);
        } else if t {
            self.cyc += 2;
        }
        self.write_ea(b, e, Sz::B, if t { 0xFF } else { 0 });
    }

    /// JMP.
    pub(crate) fn op_jmp(&mut self, b: Bus, op: u16) {
        if let Some((addr, i)) = self.ctl_ea(b, (op >> 3) & 7, op & 7) {
            self.pc = addr;
            self.cyc = JMP_CYCLES[i];
        }
    }

    /// JSR.
    pub(crate) fn op_jsr(&mut self, b: Bus, op: u16) {
        if let Some((addr, i)) = self.ctl_ea(b, (op >> 3) & 7, op & 7) {
            let ret = self.pc;
            self.push32(b, ret);
            self.pc = addr;
            self.cyc = JSR_CYCLES[i];
        }
    }

    /// RTS.
    pub(crate) fn op_rts(&mut self, b: Bus) {
        self.pc = self.pop32(b);
        self.cyc += 4;
    }

    /// RTR.
    pub(crate) fn op_rtr(&mut self, b: Bus) {
        let ccr = self.pop16(b);
        self.sr = (self.sr & 0xFF00) | (ccr & 0x1F);
        self.pc = self.pop32(b);
        self.cyc += 4;
    }

    /// RTE (privileged).
    pub(crate) fn op_rte(&mut self, b: Bus) {
        if !self.privileged() {
            return;
        }
        let sr = self.pop16(b);
        let pc = self.pop32(b);
        self.set_sr(sr);
        self.pc = pc;
        self.cyc += 4;
    }

    /// LINK.
    pub(crate) fn op_link(&mut self, b: Bus, op: u16) {
        let r = usize::from(op & 7);
        let disp = self.fetch16(b) as i16 as i32 as u32;
        let v = self.ar(r);
        self.push32(b, v);
        let sp = self.ar(7);
        self.set_ar(r, sp);
        self.set_ar(7, sp.wrapping_add(disp));
    }

    /// UNLK.
    pub(crate) fn op_unlk(&mut self, b: Bus, op: u16) {
        let r = usize::from(op & 7);
        let a = self.ar(r);
        self.set_ar(7, a);
        let v = self.pop32(b);
        self.set_ar(r, v);
    }
}
