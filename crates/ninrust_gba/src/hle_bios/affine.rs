//! BgAffineSet and ObjAffineSet (integer sine table, 8.8 results).

use super::bus::HleBus;
use super::tables::SIN_TABLE;

fn sin_cos(angle: u16) -> (i32, i32) {
    let i = usize::from(angle >> 8);
    (
        i32::from(SIN_TABLE[i]),
        i32::from(SIN_TABLE[(i + 64) & 0xFF]),
    )
}

fn matrix(sx: i32, sy: i32, angle: u16) -> [i32; 4] {
    let (sin, cos) = sin_cos(angle);
    [
        sx.wrapping_mul(cos) >> 14,
        sx.wrapping_mul(sin.wrapping_neg()) >> 14,
        sy.wrapping_mul(sin) >> 14,
        sy.wrapping_mul(cos) >> 14,
    ]
}

/// BgAffineSet: 20-byte source and destination entries. Returns cycles.
pub fn bg_affine_set(bus: &mut impl HleBus, mut src: u32, mut dst: u32, count: u32) -> u32 {
    for _ in 0..count {
        let ox = bus.read32(src) as i32;
        let oy = bus.read32(src.wrapping_add(4)) as i32;
        let cx = i32::from(bus.read16(src.wrapping_add(8)) as i16);
        let cy = i32::from(bus.read16(src.wrapping_add(10)) as i16);
        let sx = i32::from(bus.read16(src.wrapping_add(12)) as i16);
        let sy = i32::from(bus.read16(src.wrapping_add(14)) as i16);
        let ang = bus.read16(src.wrapping_add(16));
        let [a, b, c, d] = matrix(sx, sy, ang);
        for (i, v) in [a, b, c, d].into_iter().enumerate() {
            bus.write16(dst.wrapping_add(2 * i as u32), v as u16);
        }
        let x = ox.wrapping_sub(a.wrapping_mul(cx).wrapping_add(b.wrapping_mul(cy)));
        let y = oy.wrapping_sub(c.wrapping_mul(cx).wrapping_add(d.wrapping_mul(cy)));
        bus.write32(dst.wrapping_add(8), x as u32);
        bus.write32(dst.wrapping_add(12), y as u32);
        src = src.wrapping_add(20);
        dst = dst.wrapping_add(20);
    }
    40 + 100 * count
}

/// ObjAffineSet: 8-byte source entries, outputs spaced `stride` bytes. Returns cycles.
pub fn obj_affine_set(
    bus: &mut impl HleBus,
    mut src: u32,
    mut dst: u32,
    count: u32,
    stride: u32,
) -> u32 {
    for _ in 0..count {
        let sx = i32::from(bus.read16(src) as i16);
        let sy = i32::from(bus.read16(src.wrapping_add(2)) as i16);
        let ang = bus.read16(src.wrapping_add(4));
        for (i, v) in matrix(sx, sy, ang).into_iter().enumerate() {
            bus.write16(dst.wrapping_add(stride.wrapping_mul(i as u32)), v as u16);
        }
        src = src.wrapping_add(8);
        dst = dst.wrapping_add(stride.wrapping_mul(4));
    }
    40 + 60 * count
}
