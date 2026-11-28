//! CpuSet and CpuFastSet. A source below 0x02000000 (BIOS area) is ignored.

use super::bus::HleBus;

/// CpuSet; returns cycles.
pub fn cpu_set(bus: &mut impl HleBus, src: u32, dst: u32, ctl: u32) -> u32 {
    let count = ctl & 0x1F_FFFF;
    if src < 0x0200_0000 {
        return 20;
    }
    let fill = ctl & (1 << 24) != 0;
    let word = ctl & (1 << 26) != 0;
    if word {
        let (mut s, mut d) = (src & !3, dst & !3);
        let f = bus.read32(s);
        for _ in 0..count {
            let v = if fill { f } else { bus.read32(s) };
            bus.write32(d, v);
            s = s.wrapping_add(4);
            d = d.wrapping_add(4);
        }
    } else {
        let (mut s, mut d) = (src & !1, dst & !1);
        let f = bus.read16(s);
        for _ in 0..count {
            let v = if fill { f } else { bus.read16(s) };
            bus.write16(d, v);
            s = s.wrapping_add(2);
            d = d.wrapping_add(2);
        }
    }
    20 + 10 * count
}

/// CpuFastSet; returns cycles.
pub fn cpu_fast_set(bus: &mut impl HleBus, src: u32, dst: u32, ctl: u32) -> u32 {
    let count = ((ctl & 0x1F_FFFF) + 7) & !7;
    if src < 0x0200_0000 {
        return 20;
    }
    let fill = ctl & (1 << 24) != 0;
    let (mut s, mut d) = (src & !3, dst & !3);
    let f = bus.read32(s);
    for _ in 0..count {
        let v = if fill { f } else { bus.read32(s) };
        bus.write32(d, v);
        s = s.wrapping_add(4);
        d = d.wrapping_add(4);
    }
    20 + 3 * count
}
