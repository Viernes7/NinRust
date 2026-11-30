//! Flag bit masks and lookup helpers.

/// Sign flag.
pub const S: u8 = 0x80;
/// Zero flag.
pub const Z: u8 = 0x40;
/// Undocumented flag Y (bit 5).
pub const Y: u8 = 0x20;
/// Half-carry flag.
pub const H: u8 = 0x10;
/// Undocumented flag X (bit 3).
pub const X: u8 = 0x08;
/// Parity / overflow flag.
pub const P: u8 = 0x04;
/// Add/subtract flag.
pub const N: u8 = 0x02;
/// Carry flag.
pub const C: u8 = 0x01;
/// Both undocumented flags.
pub const XY: u8 = X | Y;

const fn build_parity() -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        if (i as u8).count_ones() % 2 == 0 {
            t[i] = P;
        }
        i += 1;
    }
    t
}

/// `P` set when the byte has an even number of one bits.
pub const PARITY: [u8; 256] = build_parity();

/// Sign and zero flags of an 8-bit result.
pub fn sz(v: u8) -> u8 {
    (v & S) | if v == 0 { Z } else { 0 }
}

/// Sign, zero, X, Y and parity flags of an 8-bit result.
pub fn szxyp(v: u8) -> u8 {
    sz(v) | (v & XY) | PARITY[v as usize]
}
