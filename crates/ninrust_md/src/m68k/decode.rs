//! Instruction decoding and dispatch.

use super::{Bus, M68k};

impl M68k {
    /// Executes the instruction whose first word is `op`.
    pub(crate) fn execute(&mut self, b: Bus, op: u16) {
        match op >> 12 {
            0 => self.group0(b, op),
            1..=3 => self.op_move(b, op),
            4 => self.group4(b, op),
            5 => {
                if (op >> 6) & 3 == 3 {
                    if (op >> 3) & 7 == 1 {
                        self.op_dbcc(b, op);
                    } else {
                        self.op_scc(b, op);
                    }
                } else {
                    self.op_addq(b, op);
                }
            }
            6 => self.op_bcc(b, op),
            7 => {
                if op & 0x100 == 0 {
                    self.op_moveq(op);
                } else {
                    self.illegal();
                }
            }
            8 => self.op_or_and(b, op, false),
            9 => self.op_addsub(b, op, false),
            0xB => self.op_group_b(b, op),
            0xC => self.op_or_and(b, op, true),
            0xD => self.op_addsub(b, op, true),
            0xE => {
                if (op >> 6) & 3 == 3 {
                    self.op_shift_mem(b, op);
                } else {
                    self.op_shift_reg(op);
                }
            }
            0xA | 0xF if self.line_ops_as_branch => self.op_bcc(b, op),
            0xA => {
                let pc = self.pc_start;
                self.raise(10, pc, 10);
            }
            _ => {
                let pc = self.pc_start;
                self.raise(11, pc, 10);
            }
        }
    }

    /// Group 0: immediate ops, bit ops, MOVEP, CCR/SR immediates.
    fn group0(&mut self, b: Bus, op: u16) {
        if op & 0x100 != 0 {
            if (op >> 3) & 7 == 1 {
                self.op_movep(b, op);
            } else {
                self.op_bit(b, op, true);
            }
            return;
        }
        match op >> 8 {
            8 => self.op_bit(b, op, false),
            0 | 2 | 0xA if op & 0xFF == 0x3C => self.op_imm_sr(b, op, false),
            0 | 2 | 0xA if op & 0xFF == 0x7C => self.op_imm_sr(b, op, true),
            0 | 2 | 4 | 6 | 0xA | 0xC => self.op_immediate(b, op),
            _ => self.illegal(),
        }
    }

    /// Group 4: miscellaneous.
    fn group4(&mut self, b: Bus, op: u16) {
        let mode = (op >> 3) & 7;
        if op & 0x100 != 0 {
            match (op >> 6) & 7 {
                6 => self.op_chk(b, op),
                7 => self.op_lea(b, op),
                _ => self.illegal(),
            }
            return;
        }
        let size3 = (op >> 6) & 3 == 3;
        match (op >> 8) & 0xF {
            0 if size3 => self.op_move_from_sr(b, op),
            0 => self.op_neg(b, op, true),
            2 if !size3 => self.op_clr(b, op),
            4 if size3 => self.op_move_to_ccr(b, op),
            4 => self.op_neg(b, op, false),
            6 if size3 => self.op_move_to_sr(b, op),
            6 => self.op_not(b, op),
            8 => match (op >> 6) & 3 {
                0 => self.op_nbcd(b, op),
                1 if mode == 0 => self.op_swap(op),
                1 => self.op_pea(b, op),
                _ if mode == 0 => self.op_ext(op),
                _ => self.op_movem(b, op),
            },
            0xA if !size3 => self.op_tst(b, op),
            0xA if op == 0x4AFC => self.illegal(),
            0xA => self.op_tas(b, op),
            0xC if (op >> 7) & 1 == 1 => self.op_movem(b, op),
            0xE => self.group4e(b, op),
            _ => self.illegal(),
        }
    }

    /// Group 0x4E: TRAP, LINK, UNLK, MOVE USP, RTE, RTS, JSR, JMP and friends.
    fn group4e(&mut self, b: Bus, op: u16) {
        match (op >> 4) & 0xF {
            4 => self.op_trap(op),
            5 if op & 8 == 0 => self.op_link(b, op),
            5 => self.op_unlk(b, op),
            6 => self.op_move_usp(op),
            7 => match op & 15 {
                0 => self.op_reset(),
                1 => {}
                2 => self.op_stop(b),
                3 => self.op_rte(b),
                5 => self.op_rts(b),
                6 => self.op_trapv(),
                7 => self.op_rtr(b),
                _ => self.illegal(),
            },
            8..=11 if (op >> 6) & 3 == 2 => self.op_jsr(b, op),
            8..=15 if (op >> 6) & 3 == 3 => self.op_jmp(b, op),
            _ => {
                self.illegal();
            }
        }
    }
}
