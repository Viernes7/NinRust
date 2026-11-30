//! Effective address resolution and operand access.

use super::sr::Sz;
use super::{Bus, M68k};

/// A resolved operand location.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Ea {
    /// Data register.
    Dn(usize),
    /// Address register.
    An(usize),
    /// Memory address.
    Mem(u32),
    /// Memory address reached through `-(An)` (long writes go low word first).
    Pre(u32),
    /// Immediate value.
    Imm(u32),
}

impl M68k {
    /// Increment applied to an address register for the given size (A7 keeps bytes even).
    pub(crate) fn inc_size(r: usize, sz: Sz) -> u32 {
        if sz == Sz::B && r == 7 { 2 } else { sz.bytes() }
    }

    /// Pre-decrements an address register without extra cycles.
    pub(crate) fn predec(&mut self, r: usize, sz: Sz) -> u32 {
        let a = self.ar(r).wrapping_sub(Self::inc_size(r, sz));
        self.set_ar(r, a);
        a
    }

    /// Post-increments an address register, returning the old address.
    pub(crate) fn postinc(&mut self, r: usize, sz: Sz) -> u32 {
        let a = self.ar(r);
        self.set_ar(r, a.wrapping_add(Self::inc_size(r, sz)));
        a
    }

    /// Computes an indexed address from a brief extension word.
    fn indexed(&mut self, b: Bus, base: u32) -> u32 {
        let ext = self.fetch16(b);
        let r = usize::from((ext >> 12) & 7);
        let idx = if ext & 0x8000 != 0 {
            self.ar(r)
        } else {
            self.d[r]
        };
        let idx = if ext & 0x0800 != 0 {
            idx
        } else {
            idx as u16 as i16 as i32 as u32
        };
        self.cyc += 2;
        base.wrapping_add(ext as u8 as i8 as i32 as u32)
            .wrapping_add(idx)
    }

    /// Resolves a mode/register pair, fetching extension words and applying side effects.
    pub(crate) fn ea(&mut self, b: Bus, mode: u16, reg: u16, sz: Sz) -> Ea {
        let r = usize::from(reg & 7);
        self.side = None;
        match mode & 7 {
            0 => Ea::Dn(r),
            1 => Ea::An(r),
            2 => Ea::Mem(self.ar(r)),
            3 => {
                self.side = Some((r, self.ar(r), 0));
                Ea::Mem(self.postinc(r, sz))
            }
            4 => {
                self.side = Some((r, self.ar(r), u8::from(sz == Sz::L) + 1));
                self.cyc += 2;
                Ea::Pre(self.predec(r, sz))
            }
            5 => {
                let d = self.fetch16(b) as i16 as i32 as u32;
                Ea::Mem(self.ar(r).wrapping_add(d))
            }
            6 => {
                let base = self.ar(r);
                Ea::Mem(self.indexed(b, base))
            }
            _ => match reg & 7 {
                0 => Ea::Mem(self.fetch16(b) as i16 as i32 as u32),
                1 => Ea::Mem(self.fetch32(b)),
                2 => {
                    let base = self.pc;
                    let d = self.fetch16(b) as i16 as i32 as u32;
                    Ea::Mem(base.wrapping_add(d))
                }
                3 => {
                    let base = self.pc;
                    Ea::Mem(self.indexed(b, base))
                }
                4 => {
                    let v = if sz == Sz::L {
                        self.fetch32(b)
                    } else {
                        u32::from(self.fetch16(b)) & sz.mask()
                    };
                    Ea::Imm(v)
                }
                _ => {
                    self.illegal();
                    Ea::Imm(0)
                }
            },
        }
    }

    /// Resolves a control addressing mode and returns its table index (0..7), or illegal.
    pub(crate) fn ctl_ea(&mut self, b: Bus, mode: u16, reg: u16) -> Option<(u32, usize)> {
        let idx = match (mode & 7, reg & 7) {
            (2, _) => 0,
            (5, _) => 1,
            (6, _) => 2,
            (7, 0) => 3,
            (7, 1) => 4,
            (7, 2) => 5,
            (7, 3) => 6,
            _ => {
                self.illegal();
                return None;
            }
        };
        match self.ea(b, mode, reg, Sz::L) {
            Ea::Mem(a) => Some((a, idx)),
            _ => None,
        }
    }

    /// Reads an operand.
    pub(crate) fn read_ea(&mut self, b: Bus, ea: Ea, sz: Sz) -> u32 {
        match ea {
            Ea::Dn(r) => self.d[r] & sz.mask(),
            Ea::An(r) => self.ar(r) & sz.mask(),
            Ea::Mem(a) | Ea::Pre(a) => self.read(b, a, sz),
            Ea::Imm(v) => v,
        }
    }

    /// Writes an operand (registers keep their untouched upper bits).
    pub(crate) fn write_ea(&mut self, b: Bus, ea: Ea, sz: Sz, v: u32) {
        match ea {
            Ea::Dn(r) => self.d[r] = (self.d[r] & !sz.mask()) | (v & sz.mask()),
            Ea::An(r) => self.set_ar(r, v),
            Ea::Mem(a) => self.write(b, a, sz, v, false),
            Ea::Pre(a) => self.write(b, a, sz, v, true),
            Ea::Imm(_) => {}
        }
    }

    /// Whether the location is a register (used for timing differences).
    pub(crate) fn is_reg_or_imm(ea: Ea) -> bool {
        matches!(ea, Ea::Dn(_) | Ea::An(_) | Ea::Imm(_))
    }
}
