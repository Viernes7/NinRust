//! RegisterRamReset, BitUnPack, SoundBias, MidiKey2Freq.

use super::bus::HleBus;
use super::tables::POW2_NEG_TABLE;

fn clear(bus: &mut impl HleBus, start: u32, len: u32) {
    let mut a = start;
    while a < start + len {
        bus.write32(a, 0);
        a += 4;
    }
}

const IO: u32 = 0x0400_0000;

/// RegisterRamReset; returns cycles. Everything is zeroed through the bus except
/// DISPCNT (forced blank 0x0080) and SOUNDBIAS (0x200) when their group is cleared.
pub fn ram_reset(bus: &mut impl HleBus, flags: u32) -> u32 {
    const ZONES: [(u32, u32, u32); 9] = [
        (0x01, 0x0200_0000, 0x4_0000),
        (0x02, 0x0300_0000, 0x7E00),
        (0x04, 0x0500_0000, 0x400),
        (0x08, 0x0600_0000, 0x1_8000),
        (0x10, 0x0700_0000, 0x400),
        (0x20, IO + 0x120, 0x10),
        (0x20, IO + 0x134, 0x2C),
        (0x40, IO + 0x60, 0x48),
        (0x80, IO, 0x60),
    ];
    let mut bytes = 0;
    for (bit, start, len) in ZONES {
        if flags & bit != 0 {
            clear(bus, start, len);
            bytes += len;
        }
    }
    if flags & 0x80 != 0 {
        clear(bus, IO + 0xB0, 0x70);
        bytes += 0x70;
    }
    if flags & 0x80 != 0 {
        bus.write16(IO, 0x0080);
    }
    if flags & 0x40 != 0 {
        bus.write16(IO + 0x88, 0x0200);
    }
    100 + bytes / 4
}

/// BitUnPack; `info` points to the unpack descriptor. Returns cycles.
pub fn bit_unpack(bus: &mut impl HleBus, src: u32, dst: u32, info: u32) -> u32 {
    let len = u32::from(bus.read16(info));
    let sw = u32::from(bus.read8(info.wrapping_add(2)));
    let dw = u32::from(bus.read8(info.wrapping_add(3)));
    let off = bus.read32(info.wrapping_add(4));
    if !matches!(sw, 1 | 2 | 4 | 8) || dw == 0 || dw > 32 {
        return 20;
    }
    let (base, zero) = (off & 0x7FFF_FFFF, off & 0x8000_0000 != 0);
    let (mut acc, mut nbits, mut d) = (0u32, 0u32, dst & !3);
    for i in 0..len {
        let byte = u32::from(bus.read8(src.wrapping_add(i)));
        for k in 0..8 / sw {
            let mut v = (byte >> (k * sw)) & ((1 << sw) - 1);
            if v != 0 || zero {
                v = v.wrapping_add(base);
            }
            if dw < 32 {
                v &= (1 << dw) - 1;
            }
            acc |= v << nbits;
            nbits += dw;
            if nbits >= 32 {
                bus.write32(d, acc);
                d = d.wrapping_add(4);
                acc = 0;
                nbits = 0;
            }
        }
    }
    50 + 10 * len
}

/// SoundBias: keeps SOUNDBIAS bits 10-15, sets the bias level to 0x200 or 0.
pub fn sound_bias(bus: &mut impl HleBus, r0: u32) {
    let old = bus.read16(IO + 0x88);
    let bias = if r0 != 0 { 0x200 } else { 0 };
    bus.write16(IO + 0x88, (old & 0xFC00) | bias);
}

/// MidiKey2Freq(wa, mk, fp): `freq(wa+4) / 2^((180 - mk - fp/256) / 12)`.
/// Accuracy: exponent quantised to 1/256 octave (error under 0.3 percent).
pub fn midi_key_to_freq(bus: &mut impl HleBus, wa: u32, mk: u32, fp: u32) -> u32 {
    let base = u64::from(bus.read32(wa.wrapping_add(4)));
    let x = (180u32 * 256)
        .wrapping_sub((mk & 0xFF) * 256)
        .wrapping_sub(fp & 0xFF);
    let (n, frac) = (x / 3072, x % 3072);
    let m = u64::from(POW2_NEG_TABLE[(frac / 12) as usize]);
    let v = (base * m) >> 16;
    if n >= 40 { 0 } else { (v >> n) as u32 }
}
