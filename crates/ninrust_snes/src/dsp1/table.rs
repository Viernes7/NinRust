//! Opcode table: maps command bytes (with their aliases) to a function and word counts.

/// DSP-1 command functions. Aliased opcodes share one variant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    Multiply,
    MultiplyPlus,
    Inverse,
    Triangle,
    Radius,
    Range,
    Range2,
    Distance,
    Rotate,
    Polar,
    Parameter,
    Raster,
    Project,
    Target,
    /// Attitude with matrix index 0..=2 (A, B, C).
    Attitude(usize),
    Objective(usize),
    Subjective(usize),
    Scalar(usize),
    Gyrate,
    MemoryTest,
    RomDump,
}

/// Returns `(function, parameter words, result words)` for an opcode, or `None` if unknown.
pub fn lookup(op: u8) -> Option<(Cmd, u8, u16)> {
    Some(match op {
        0x00 => (Cmd::Multiply, 2, 1),
        0x20 => (Cmd::MultiplyPlus, 2, 1),
        0x10 | 0x30 => (Cmd::Inverse, 2, 2),
        0x04 | 0x24 => (Cmd::Triangle, 2, 2),
        0x08 => (Cmd::Radius, 3, 2),
        0x18 => (Cmd::Range, 4, 1),
        0x38 => (Cmd::Range2, 4, 1),
        0x28 => (Cmd::Distance, 3, 1),
        0x0C | 0x2C => (Cmd::Rotate, 3, 2),
        0x1C | 0x3C => (Cmd::Polar, 6, 3),
        0x02 | 0x12 | 0x22 | 0x32 => (Cmd::Parameter, 7, 4),
        0x0A | 0x1A | 0x2A | 0x3A => (Cmd::Raster, 1, 4),
        0x06 | 0x16 | 0x26 | 0x36 => (Cmd::Project, 3, 3),
        0x0E | 0x1E | 0x2E | 0x3E => (Cmd::Target, 2, 2),
        0x01 | 0x05 | 0x31 | 0x35 => (Cmd::Attitude(0), 4, 0),
        0x11 | 0x15 => (Cmd::Attitude(1), 4, 0),
        0x21 | 0x25 => (Cmd::Attitude(2), 4, 0),
        0x0D | 0x09 | 0x39 | 0x3D => (Cmd::Objective(0), 3, 3),
        0x19 | 0x1D => (Cmd::Objective(1), 3, 3),
        0x29 | 0x2D => (Cmd::Objective(2), 3, 3),
        0x03 | 0x33 => (Cmd::Subjective(0), 3, 3),
        0x13 => (Cmd::Subjective(1), 3, 3),
        0x23 => (Cmd::Subjective(2), 3, 3),
        0x0B | 0x3B => (Cmd::Scalar(0), 3, 1),
        0x1B => (Cmd::Scalar(1), 3, 1),
        0x2B => (Cmd::Scalar(2), 3, 1),
        0x14 | 0x34 => (Cmd::Gyrate, 6, 3),
        0x0F | 0x2F => (Cmd::MemoryTest, 1, 1),
        0x1F => (Cmd::RomDump, 1, 1024),
        _ => return None,
    })
}
