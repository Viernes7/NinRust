//! LZ77, run-length and difference-filter decompressors.

use super::bus::HleBus;

/// Byte sink: direct 8-bit writes (WRAM) or buffered 16-bit writes (VRAM).
pub struct Out {
    addr: u32,
    vram: bool,
    pending: Option<u8>,
    pub written: u32,
}

impl Out {
    pub fn new(addr: u32, vram: bool) -> Self {
        Out {
            addr,
            vram,
            pending: None,
            written: 0,
        }
    }
    pub fn push(&mut self, bus: &mut impl HleBus, b: u8) {
        self.written += 1;
        if !self.vram {
            bus.write8(self.addr, b);
            self.addr = self.addr.wrapping_add(1);
        } else if let Some(lo) = self.pending.take() {
            bus.write16(self.addr & !1, u16::from(lo) | (u16::from(b) << 8));
            self.addr = self.addr.wrapping_add(2);
        } else {
            self.pending = Some(b);
        }
    }
}

/// LZ77 (type 1); returns cycles.
pub fn lz77(bus: &mut impl HleBus, src: u32, dst: u32, vram: bool) -> u32 {
    let hdr = bus.read32(src);
    let size = hdr >> 8;
    let mut s = src.wrapping_add(4);
    let mut out = Out::new(dst, vram);
    let mut ring = [0u8; 4096];
    while out.written < size {
        let flags = bus.read8(s);
        s = s.wrapping_add(1);
        for bit in (0..8).rev() {
            if out.written >= size {
                break;
            }
            if flags & (1 << bit) != 0 {
                let b1 = u32::from(bus.read8(s));
                let b2 = u32::from(bus.read8(s.wrapping_add(1)));
                s = s.wrapping_add(2);
                let len = (b1 >> 4) + 3;
                let disp = (((b1 & 0xF) << 8) | b2) + 1;
                for _ in 0..len {
                    if out.written >= size {
                        break;
                    }
                    let v = ring[(out.written.wrapping_sub(disp) & 0xFFF) as usize];
                    ring[(out.written & 0xFFF) as usize] = v;
                    out.push(bus, v);
                }
            } else {
                let v = bus.read8(s);
                s = s.wrapping_add(1);
                ring[(out.written & 0xFFF) as usize] = v;
                out.push(bus, v);
            }
        }
    }
    50 + 8 * size
}

/// Run-length (type 3); returns cycles.
pub fn rle(bus: &mut impl HleBus, src: u32, dst: u32, vram: bool) -> u32 {
    let size = bus.read32(src) >> 8;
    let mut s = src.wrapping_add(4);
    let mut out = Out::new(dst, vram);
    while out.written < size {
        let f = bus.read8(s);
        s = s.wrapping_add(1);
        if f & 0x80 != 0 {
            let len = u32::from(f & 0x7F) + 3;
            let v = bus.read8(s);
            s = s.wrapping_add(1);
            for _ in 0..len {
                if out.written < size {
                    out.push(bus, v);
                }
            }
        } else {
            for _ in 0..u32::from(f & 0x7F) + 1 {
                let v = bus.read8(s);
                s = s.wrapping_add(1);
                if out.written < size {
                    out.push(bus, v);
                }
            }
        }
    }
    50 + 6 * size
}

/// Diff 8-bit unfilter; returns cycles.
pub fn diff8(bus: &mut impl HleBus, src: u32, dst: u32, vram: bool) -> u32 {
    let size = bus.read32(src) >> 8;
    let mut out = Out::new(dst, vram);
    let mut acc = 0u8;
    for i in 0..size {
        acc = acc.wrapping_add(bus.read8(src.wrapping_add(4 + i)));
        out.push(bus, acc);
    }
    50 + 6 * size
}

/// Diff 16-bit unfilter; returns cycles.
pub fn diff16(bus: &mut impl HleBus, src: u32, dst: u32) -> u32 {
    let size = bus.read32(src) >> 8;
    let mut acc = 0u16;
    for i in 0..size / 2 {
        acc = acc.wrapping_add(bus.read16(src.wrapping_add(4 + 2 * i) & !1));
        bus.write16(dst.wrapping_add(2 * i) & !1, acc);
    }
    50 + 6 * size
}
