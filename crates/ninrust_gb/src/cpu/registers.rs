//! SM83 register file and flag helpers.

/// Zero flag mask (bit 7 of F).
pub const FLAG_Z: u8 = 0x80;
/// Subtract flag mask (bit 6 of F).
pub const FLAG_N: u8 = 0x40;
/// Half-carry flag mask (bit 5 of F).
pub const FLAG_H: u8 = 0x20;
/// Carry flag mask (bit 4 of F).
pub const FLAG_C: u8 = 0x10;

/// The SM83 register set. The low nibble of `f` is always zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registers {
    /// Accumulator.
    pub a: u8,
    /// Flags (Z N H C in bits 7..4).
    pub f: u8,
    /// Register B.
    pub b: u8,
    /// Register C.
    pub c: u8,
    /// Register D.
    pub d: u8,
    /// Register E.
    pub e: u8,
    /// Register H.
    pub h: u8,
    /// Register L.
    pub l: u8,
    /// Stack pointer.
    pub sp: u16,
    /// Program counter.
    pub pc: u16,
}

impl Registers {
    /// Register state right after the DMG boot ROM hands over to the cartridge.
    pub fn post_boot_dmg() -> Self {
        Self {
            a: 0x01,
            f: 0xB0,
            b: 0x00,
            c: 0x13,
            d: 0x00,
            e: 0xD8,
            h: 0x01,
            l: 0x4D,
            sp: 0xFFFE,
            pc: 0x0100,
        }
    }

    /// Register state right after the CGB boot ROM hands over (A = 0x11 flags a Color console).
    pub fn post_boot_cgb() -> Self {
        Self {
            a: 0x11,
            f: 0x80,
            b: 0x00,
            c: 0x00,
            d: 0xFF,
            e: 0x56,
            h: 0x00,
            l: 0x0D,
            sp: 0xFFFE,
            pc: 0x0100,
        }
    }

    /// Returns the AF pair.
    pub fn af(&self) -> u16 {
        u16::from_be_bytes([self.a, self.f])
    }
    /// Returns the BC pair.
    pub fn bc(&self) -> u16 {
        u16::from_be_bytes([self.b, self.c])
    }
    /// Returns the DE pair.
    pub fn de(&self) -> u16 {
        u16::from_be_bytes([self.d, self.e])
    }
    /// Returns the HL pair.
    pub fn hl(&self) -> u16 {
        u16::from_be_bytes([self.h, self.l])
    }
    /// Sets AF; the low nibble of F is forced to zero.
    pub fn set_af(&mut self, v: u16) {
        self.a = (v >> 8) as u8;
        self.f = (v as u8) & 0xF0;
    }
    /// Sets BC.
    pub fn set_bc(&mut self, v: u16) {
        self.b = (v >> 8) as u8;
        self.c = v as u8;
    }
    /// Sets DE.
    pub fn set_de(&mut self, v: u16) {
        self.d = (v >> 8) as u8;
        self.e = v as u8;
    }
    /// Sets HL.
    pub fn set_hl(&mut self, v: u16) {
        self.h = (v >> 8) as u8;
        self.l = v as u8;
    }

    /// Returns whether every bit of `mask` is set in F.
    pub fn flag(&self, mask: u8) -> bool {
        self.f & mask == mask
    }
    /// Sets or clears the flag bits in `mask`.
    pub fn set_flag(&mut self, mask: u8, on: bool) {
        if on {
            self.f |= mask;
        } else {
            self.f &= !mask;
        }
    }
    /// Overwrites all four flags at once.
    pub fn set_flags(&mut self, z: bool, n: bool, h: bool, c: bool) {
        self.f = (u8::from(z) << 7) | (u8::from(n) << 6) | (u8::from(h) << 5) | (u8::from(c) << 4);
    }
}
