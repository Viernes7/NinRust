//! HuffUnComp (SWI 0x13).

use super::bus::HleBus;

/// Decompress; output is written as 32-bit words. Returns cycles.
pub fn huff(bus: &mut impl HleBus, src: u32, dst: u32) -> u32 {
    let hdr = bus.read32(src);
    let bits = hdr & 0xF;
    let size = hdr >> 8;
    if bits == 0 || bits > 8 {
        return 20;
    }
    let tree = src.wrapping_add(4);
    let mut s = tree.wrapping_add((u32::from(bus.read8(tree)) + 1) * 2);
    let mut d = dst & !3;
    let (mut acc, mut shift, mut written) = (0u32, 0u32, 0u32);
    let mut cur = 0u32;
    let mut left = 0u32;
    while written < size {
        let mut node = tree.wrapping_add(1);
        loop {
            if left == 0 {
                cur = bus.read32(s & !3);
                s = s.wrapping_add(4);
                left = 32;
            }
            let bit = cur >> 31;
            cur <<= 1;
            left -= 1;
            let n = bus.read8(node);
            let next = (node & !1)
                .wrapping_add((u32::from(n & 0x3F) + 1) * 2)
                .wrapping_add(bit);
            let leaf = n & (0x80 >> (1 - bit)) != 0;
            if leaf {
                let data = u32::from(bus.read8(next));
                acc |= (data & ((1 << bits) - 1)) << shift;
                shift += bits;
                break;
            }
            node = next;
        }
        if shift >= 32 {
            bus.write32(d, acc);
            d = d.wrapping_add(4);
            acc = 0;
            shift = 0;
            written += 4;
        }
    }
    50 + 8 * size
}
