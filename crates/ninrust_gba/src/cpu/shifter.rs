//! Barrel shifter. Each function returns `(result, carry_out)`.

/// Shift kinds (instruction bits 6..5).
pub(crate) const LSL: u32 = 0;
pub(crate) const LSR: u32 = 1;
pub(crate) const ASR: u32 = 2;

/// Shift with an amount encoded in the instruction (0 has special meanings).
pub(crate) fn shift_imm(kind: u32, v: u32, amt: u32, c: bool) -> (u32, bool) {
    if amt == 0 {
        return match kind {
            LSL => (v, c),
            LSR => (0, v >> 31 != 0),
            ASR => (((v as i32) >> 31) as u32, v >> 31 != 0),
            _ => (((c as u32) << 31) | (v >> 1), v & 1 != 0),
        };
    }
    shift_reg(kind, v, amt, c)
}

/// Shift with an amount taken from a register (low byte; 0 leaves value and carry alone).
pub(crate) fn shift_reg(kind: u32, v: u32, amt: u32, c: bool) -> (u32, bool) {
    if amt == 0 {
        return (v, c);
    }
    match kind {
        LSL => match amt {
            1..=31 => (v << amt, (v >> (32 - amt)) & 1 != 0),
            32 => (0, v & 1 != 0),
            _ => (0, false),
        },
        LSR => match amt {
            1..=31 => (v >> amt, (v >> (amt - 1)) & 1 != 0),
            32 => (0, v >> 31 != 0),
            _ => (0, false),
        },
        ASR => {
            if amt < 32 {
                (((v as i32) >> amt) as u32, (v >> (amt - 1)) & 1 != 0)
            } else {
                (((v as i32) >> 31) as u32, v >> 31 != 0)
            }
        }
        _ => {
            let a = amt & 31;
            if a == 0 {
                (v, v >> 31 != 0)
            } else {
                (v.rotate_right(a), (v >> (a - 1)) & 1 != 0)
            }
        }
    }
}
