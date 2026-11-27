//! Opcode decoding: maps each of the 256 opcodes to an operation and an
//! addressing mode.

/// Addressing modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Imp,
    Acc,
    Imm,
    Zp,
    Zpx,
    Zpy,
    Abs,
    Abx,
    Aby,
    Izx,
    Izy,
}

/// Operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
    // Read operations.
    Lda,
    Ldx,
    Ldy,
    And,
    Ora,
    Eor,
    Adc,
    Sbc,
    Cmp,
    Cpx,
    Cpy,
    Bit,
    Nop,
    Lax,
    Anc,
    Alr,
    Arr,
    Axs,
    Ane,
    Lxa,
    Las,
    // Store operations.
    Sta,
    Stx,
    Sty,
    Sax,
    Sha,
    Shx,
    Shy,
    Tas,
    // Read-modify-write operations.
    Asl,
    Lsr,
    Rol,
    Ror,
    Inc,
    Dec,
    Slo,
    Rla,
    Sre,
    Rra,
    Dcp,
    Isc,
    // Implied operations.
    Tax,
    Tay,
    Txa,
    Tya,
    Tsx,
    Txs,
    Inx,
    Iny,
    Dex,
    Dey,
    Clc,
    Sec,
    Cli,
    Sei,
    Clv,
    Cld,
    Sed,
    // Stack and control flow.
    Pha,
    Php,
    Pla,
    Plp,
    Brk,
    Jsr,
    Rts,
    Rti,
    Jmp,
    JmpInd,
    Branch,
    Kil,
}

/// How an operation touches memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    Read,
    Write,
    Rmw,
}

impl Op {
    /// Memory access class of operations that take an effective address.
    pub(super) fn access(self) -> Access {
        use Op::*;
        match self {
            Sta | Stx | Sty | Sax | Sha | Shx | Shy | Tas => Access::Write,
            Asl | Lsr | Rol | Ror | Inc | Dec | Slo | Rla | Sre | Rra | Dcp | Isc => Access::Rmw,
            _ => Access::Read,
        }
    }
}

/// Decodes an opcode into its operation and addressing mode.
pub(super) fn decode(opcode: u8) -> (Op, Mode) {
    use Mode::*;
    use Op::*;
    match opcode {
        0x00 => (Brk, Imp),
        0x20 => (Jsr, Abs),
        0x40 => (Rti, Imp),
        0x60 => (Rts, Imp),
        0x08 => (Php, Imp),
        0x28 => (Plp, Imp),
        0x48 => (Pha, Imp),
        0x68 => (Pla, Imp),
        0x4C => (Jmp, Abs),
        0x6C => (JmpInd, Imp),
        0x10 | 0x30 | 0x50 | 0x70 | 0x90 | 0xB0 | 0xD0 | 0xF0 => (Branch, Imp),
        0x18 => (Clc, Imp),
        0x38 => (Sec, Imp),
        0x58 => (Cli, Imp),
        0x78 => (Sei, Imp),
        0xB8 => (Clv, Imp),
        0xD8 => (Cld, Imp),
        0xF8 => (Sed, Imp),
        0x88 => (Dey, Imp),
        0xA8 => (Tay, Imp),
        0xC8 => (Iny, Imp),
        0xE8 => (Inx, Imp),
        0x98 => (Tya, Imp),
        0x8A => (Txa, Imp),
        0x9A => (Txs, Imp),
        0xAA => (Tax, Imp),
        0xBA => (Tsx, Imp),
        0xCA => (Dex, Imp),
        0xEA | 0x1A | 0x3A | 0x5A | 0x7A | 0xDA | 0xFA => (Nop, Imp),
        0x02 | 0x12 | 0x22 | 0x32 | 0x42 | 0x52 | 0x62 | 0x72 | 0x92 | 0xB2 | 0xD2 | 0xF2 => {
            (Kil, Imp)
        }
        0x80 | 0x82 | 0x89 | 0xC2 | 0xE2 => (Nop, Imm),
        0x04 | 0x44 | 0x64 => (Nop, Zp),
        0x14 | 0x34 | 0x54 | 0x74 | 0xD4 | 0xF4 => (Nop, Zpx),
        0x0C => (Nop, Abs),
        0x1C | 0x3C | 0x5C | 0x7C | 0xDC | 0xFC => (Nop, Abx),
        0x8B => (Ane, Imm),
        0xAB => (Lxa, Imm),
        0x0B | 0x2B => (Anc, Imm),
        0x4B => (Alr, Imm),
        0x6B => (Arr, Imm),
        0xCB => (Axs, Imm),
        0xEB => (Sbc, Imm),
        0x93 => (Sha, Izy),
        0x9F => (Sha, Aby),
        0x9B => (Tas, Aby),
        0x9C => (Shy, Abx),
        0x9E => (Shx, Aby),
        0xBB => (Las, Aby),
        0x96 => (Stx, Zpy),
        0xB6 => (Ldx, Zpy),
        0xBE => (Ldx, Aby),
        0x97 => (Sax, Zpy),
        0xB7 | 0xBF => (Lax, if opcode == 0xB7 { Zpy } else { Aby }),
        _ => decode_regular(opcode),
    }
}

/// Decodes the regular `aaabbbcc` part of the opcode matrix.
fn decode_regular(opcode: u8) -> (Op, Mode) {
    use Mode::*;
    use Op::*;
    let aaa = usize::from(opcode >> 5);
    let bbb = usize::from((opcode >> 2) & 7);
    match opcode & 3 {
        0 => {
            let op = [Nop, Bit, Nop, Nop, Sty, Ldy, Cpy, Cpx][aaa];
            let mode = [Imm, Zp, Imp, Abs, Imp, Zpx, Imp, Abx][bbb];
            (op, mode)
        }
        1 => {
            let op = [Ora, And, Eor, Adc, Sta, Lda, Cmp, Sbc][aaa];
            let mode = [Izx, Zp, Imm, Abs, Izy, Zpx, Aby, Abx][bbb];
            (op, mode)
        }
        2 => {
            let op = [Asl, Rol, Lsr, Ror, Stx, Ldx, Dec, Inc][aaa];
            let mode = [Imm, Zp, Acc, Abs, Imp, Zpx, Imp, Abx][bbb];
            (op, mode)
        }
        _ => {
            let op = [Slo, Rla, Sre, Rra, Sax, Lax, Dcp, Isc][aaa];
            let mode = [Izx, Zp, Imm, Abs, Izy, Zpx, Aby, Abx][bbb];
            (op, mode)
        }
    }
}
