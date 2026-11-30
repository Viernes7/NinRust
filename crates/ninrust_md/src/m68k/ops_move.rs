//! Data movement: MOVE, MOVEA, MOVEQ, MOVEM, MOVEP, LEA, PEA.

use super::ea::Ea;
use super::sr::Sz;
use super::{Bus, M68k};

/// Total cycles of LEA by control addressing mode index.
const LEA_CYCLES: [u32; 7] = [4, 8, 12, 8, 12, 8, 12];
/// Total cycles of PEA by control addressing mode index.
const PEA_CYCLES: [u32; 7] = [12, 16, 20, 16, 20, 16, 20];

impl M68k {
    /// MOVE and MOVEA (groups 1, 2, 3).
    pub(crate) fn op_move(&mut self, b: Bus, op: u16) {
        let sz = match op >> 12 {
            1 => Sz::B,
            3 => Sz::W,
            _ => Sz::L,
        };
        let dm = (op >> 6) & 7;
        let dr = (op >> 9) & 7;
        let se = self.ea(b, (op >> 3) & 7, op & 7, sz);
        let v = self.read_ea(b, se, sz);
        if self.fault.is_some() {
            return;
        }
        if dm == 1 {
            if sz == Sz::B {
                self.illegal();
            } else {
                self.set_ar(usize::from(dr), sz.sext(v));
            }
            return;
        }
        let de = self.ea(b, dm, dr, sz);
        if let Ea::Pre(_) = de {
            self.cyc -= 2;
        }
        self.logic_flags(v, sz);
        self.write_ea(b, de, sz, v);
        if let Some(f) = self.fault.as_mut()
            && !f.read
            && f.cyc >= 4
        {
            // The next-instruction prefetch overlaps the write differently per mode.
            if let Ea::Pre(_) = de {
                f.pc = f.pc.wrapping_add(2);
                f.cyc += 4;
            } else if dm == 7 && dr == 1 && matches!(se, Ea::Mem(_) | Ea::Pre(_)) {
                f.pc = f.pc.wrapping_sub(2);
                f.cyc -= 4;
            }
        }
    }

    /// MOVEQ.
    pub(crate) fn op_moveq(&mut self, op: u16) {
        let v = op as u8 as i8 as i32 as u32;
        self.d[usize::from((op >> 9) & 7)] = v;
        self.logic_flags(v, Sz::L);
    }

    /// LEA.
    pub(crate) fn op_lea(&mut self, b: Bus, op: u16) {
        if let Some((addr, i)) = self.ctl_ea(b, (op >> 3) & 7, op & 7) {
            self.set_ar(usize::from((op >> 9) & 7), addr);
            self.cyc = LEA_CYCLES[i];
        }
    }

    /// PEA.
    pub(crate) fn op_pea(&mut self, b: Bus, op: u16) {
        if let Some((addr, i)) = self.ctl_ea(b, (op >> 3) & 7, op & 7) {
            self.push32(b, addr);
            self.cyc = PEA_CYCLES[i];
        }
    }

    /// Value of register `i` in MOVEM order (0..7 = D0..D7, 8..15 = A0..A7).
    fn movem_reg(&self, i: usize) -> u32 {
        if i < 8 { self.d[i] } else { self.ar(i - 8) }
    }

    /// Writes register `i` in MOVEM order.
    fn set_movem_reg(&mut self, i: usize, v: u32) {
        if i < 8 {
            self.d[i] = v;
        } else {
            self.set_ar(i - 8, v);
        }
    }

    /// MOVEM in both directions.
    pub(crate) fn op_movem(&mut self, b: Bus, op: u16) {
        let sz = if op & 0x40 != 0 { Sz::L } else { Sz::W };
        let mask = self.fetch16(b);
        let (mode, r) = ((op >> 3) & 7, usize::from(op & 7));
        if op & 0x400 == 0 {
            if mode == 4 {
                let mut addr = self.ar(r);
                let snapshot: Vec<u32> = (0..16).map(|i| self.movem_reg(i)).collect();
                for i in 0..16 {
                    if mask & (1 << i) != 0 {
                        addr = addr.wrapping_sub(sz.bytes());
                        self.write(b, addr, sz, snapshot[15 - i], false);
                    }
                }
                self.set_ar(r, addr);
                return;
            }
            if mode <= 1 || mode == 3 {
                self.illegal();
                return;
            }
            let Some((mut addr, _)) = self.ctl_ea_keep(b, mode, op & 7) else {
                return;
            };
            for i in 0..16 {
                if mask & (1 << i) != 0 {
                    let v = self.movem_reg(i);
                    self.write(b, addr, sz, v, false);
                    addr = addr.wrapping_add(sz.bytes());
                }
            }
        } else {
            let mut addr = if mode == 3 {
                self.ar(r)
            } else if mode <= 1 || mode == 4 {
                self.illegal();
                return;
            } else {
                match self.ctl_ea_keep(b, mode, op & 7) {
                    Some((a, _)) => a,
                    None => return,
                }
            };
            for i in 0..16 {
                if mask & (1 << i) != 0 {
                    let v = sz.sext(self.read(b, addr, sz));
                    self.set_movem_reg(i, v);
                    addr = addr.wrapping_add(sz.bytes());
                }
            }
            if mode == 3 {
                self.set_ar(r, addr);
            }
            self.cyc += 4;
        }
    }

    /// Like `ctl_ea` but keeps the cycles accumulated by the address calculation.
    fn ctl_ea_keep(&mut self, b: Bus, mode: u16, reg: u16) -> Option<(u32, usize)> {
        self.ctl_ea(b, mode, reg)
    }

    /// MOVEP.
    pub(crate) fn op_movep(&mut self, b: Bus, op: u16) {
        let d = usize::from((op >> 9) & 7);
        let a = usize::from(op & 7);
        let disp = self.fetch16(b) as i16 as i32 as u32;
        let addr = self.ar(a).wrapping_add(disp);
        let long = op & 0x40 != 0;
        let n = if long { 4 } else { 2 };
        if op & 0x80 == 0 {
            let mut v = 0u32;
            for i in 0..n {
                v = (v << 8) | u32::from(self.rd8(b, addr.wrapping_add(2 * i)));
            }
            if long {
                self.d[d] = v;
            } else {
                self.d[d] = (self.d[d] & 0xFFFF_0000) | v;
            }
        } else {
            let v = self.d[d];
            for i in 0..n {
                let shift = 8 * (n - 1 - i);
                self.wr8(b, addr.wrapping_add(2 * i), (v >> shift) as u8);
            }
        }
    }
}
