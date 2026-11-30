//! System control: SR/CCR moves, TRAP, CHK, STOP, RESET and similar.

use super::ea::Ea;
use super::sr::{N, Sz};
use super::{Bus, M68k};

impl M68k {
    /// MOVE from SR.
    pub(crate) fn op_move_from_sr(&mut self, b: Bus, op: u16) {
        let e = self.ea(b, (op >> 3) & 7, op & 7, Sz::W);
        if let Ea::Dn(_) = e {
            self.cyc += 2;
        } else {
            self.read_ea(b, e, Sz::W);
        }
        let sr = u32::from(self.sr);
        self.write_ea(b, e, Sz::W, sr);
    }

    /// MOVE to CCR.
    pub(crate) fn op_move_to_ccr(&mut self, b: Bus, op: u16) {
        let e = self.ea(b, (op >> 3) & 7, op & 7, Sz::W);
        let v = self.read_ea(b, e, Sz::W) as u16;
        self.sr = (self.sr & 0xFF00) | (v & 0x1F);
        self.cyc += 4;
    }

    /// MOVE to SR (privileged).
    pub(crate) fn op_move_to_sr(&mut self, b: Bus, op: u16) {
        if !self.privileged() {
            return;
        }
        let e = self.ea(b, (op >> 3) & 7, op & 7, Sz::W);
        let v = self.read_ea(b, e, Sz::W) as u16;
        self.set_sr(v);
        self.cyc += 4;
    }

    /// MOVE USP (privileged).
    pub(crate) fn op_move_usp(&mut self, op: u16) {
        if !self.privileged() {
            return;
        }
        let r = usize::from(op & 7);
        if op & 8 == 0 {
            self.usp = self.ar(r);
        } else {
            let usp = self.usp;
            self.set_ar(r, usp);
        }
    }

    /// ORI/ANDI/EORI to CCR (`sr == false`) or SR (privileged).
    pub(crate) fn op_imm_sr(&mut self, b: Bus, op: u16, to_sr: bool) {
        if to_sr && !self.privileged() {
            return;
        }
        let imm = self.fetch16(b);
        let (cur, mask) = if to_sr {
            (self.sr, 0xFFFF)
        } else {
            (self.sr & 0x1F, 0x1F)
        };
        let imm = imm & mask;
        let new = match op >> 8 {
            0x00 => cur | imm,
            0x02 => cur & imm,
            _ => cur ^ imm,
        };
        if to_sr {
            self.set_sr(new);
        } else {
            self.sr = (self.sr & 0xFF00) | (new & 0x1F);
        }
        self.cyc += 8;
    }

    /// TRAP #n.
    pub(crate) fn op_trap(&mut self, op: u16) {
        let pc = self.pc;
        self.raise(32 + u32::from(op & 15), pc, 10);
    }

    /// TRAPV.
    pub(crate) fn op_trapv(&mut self) {
        if self.flag(super::sr::V) {
            let pc = self.pc;
            self.raise(7, pc, 10);
        }
    }

    /// CHK.
    pub(crate) fn op_chk(&mut self, b: Bus, op: u16) {
        let reg = usize::from((op >> 9) & 7);
        let e = self.ea(b, (op >> 3) & 7, op & 7, Sz::W);
        let bound = self.read_ea(b, e, Sz::W) as u16 as i16;
        let v = self.d[reg] as u16 as i16;
        self.cyc += 6;
        if v < 0 || v > bound {
            self.setf(N, v < 0);
            let pc = self.pc;
            self.raise(6, pc, 10);
        }
    }

    /// STOP (privileged).
    pub(crate) fn op_stop(&mut self, b: Bus) {
        if !self.privileged() {
            return;
        }
        let v = self.fetch16(b);
        self.set_sr(v);
        self.stopped = true;
        self.cyc = 4;
    }

    /// RESET instruction (privileged); the bus has no reset line, so only the cost is modelled.
    pub(crate) fn op_reset(&mut self) {
        if self.privileged() {
            self.cyc += 128;
        }
    }
}
