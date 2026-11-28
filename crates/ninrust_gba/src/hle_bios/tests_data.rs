//! Tests of the memory-based SWIs over a sparse mock bus.

use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Mock(pub BTreeMap<u32, u8>);

impl HleBus for Mock {
    fn read8(&mut self, a: u32) -> u8 {
        *self.0.get(&a).unwrap_or(&0)
    }
    fn read16(&mut self, a: u32) -> u16 {
        u16::from(self.read8(a)) | u16::from(self.read8(a + 1)) << 8
    }
    fn read32(&mut self, a: u32) -> u32 {
        u32::from(self.read16(a)) | u32::from(self.read16(a + 2)) << 16
    }
    fn write8(&mut self, a: u32, v: u8) {
        self.0.insert(a, v);
    }
    fn write16(&mut self, a: u32, v: u16) {
        self.write8(a, v as u8);
        self.write8(a + 1, (v >> 8) as u8);
    }
    fn write32(&mut self, a: u32, v: u32) {
        self.write16(a, v as u16);
        self.write16(a + 2, (v >> 16) as u16);
    }
}

impl Mock {
    pub fn load(&mut self, a: u32, d: &[u8]) {
        for (i, b) in d.iter().enumerate() {
            self.0.insert(a + i as u32, *b);
        }
    }
    pub fn dump(&mut self, a: u32, n: usize) -> Vec<u8> {
        (0..n as u32).map(|i| self.read8(a + i)).collect()
    }
}

pub fn run(n: u8, m: &mut Mock, regs: [u32; 4]) -> (Cpu, SwiOutcome) {
    let mut cpu = Cpu::new();
    for (i, v) in regs.into_iter().enumerate() {
        cpu.set_reg(i, v);
    }
    let o = execute_swi(n, &mut cpu, m);
    (cpu, o)
}

const S: u32 = 0x0200_0000;
const D: u32 = 0x0300_0000;

#[test]
fn cpuset_copy_fill() {
    let mut m = Mock::default();
    m.load(S, &[1, 2, 3, 4, 5, 6, 7, 8]);
    run(0x0B, &mut m, [S, D, 4, 0]);
    assert_eq!(m.dump(D, 8), [1, 2, 3, 4, 5, 6, 7, 8]);
    run(0x0B, &mut m, [S, D + 0x10, (1 << 24) | (1 << 26) | 2, 0]);
    assert_eq!(m.dump(D + 0x10, 8), [1, 2, 3, 4, 1, 2, 3, 4]);
    run(0x0B, &mut m, [S, D + 0x20, (1 << 24) | 3, 0]);
    assert_eq!(m.dump(D + 0x20, 6), [1, 2, 1, 2, 1, 2]);
    run(0x0B, &mut m, [0x100, D + 0x30, 4, 0]);
    assert_eq!(m.read8(D + 0x30), 0);
}

#[test]
fn cpufastset_rounds_up() {
    let mut m = Mock::default();
    m.write32(S, 0xAABBCCDD);
    run(0x0C, &mut m, [S, D, (1 << 24) | 1, 0]);
    assert_eq!(m.read32(D + 28), 0xAABBCCDD);
    assert_eq!(m.read32(D + 32), 0);
}

#[test]
fn lz77_backref() {
    let mut m = Mock::default();
    // size 8: literals 'A','B', then ref len 6 disp 2
    m.load(S, &[0x10, 8, 0, 0, 0b0010_0000, b'A', b'B', 0x30, 0x01]);
    run(0x11, &mut m, [S, D, 0, 0]);
    assert_eq!(m.dump(D, 8), b"ABABABAB");
    run(0x12, &mut m, [S, D + 0x100, 0, 0]);
    assert_eq!(m.dump(D + 0x100, 8), b"ABABABAB");
}

#[test]
fn rle_stream() {
    let mut m = Mock::default();
    m.load(S, &[0x30, 6, 0, 0, 0x81, 7, 0x01, 1, 2]);
    run(0x14, &mut m, [S, D, 0, 0]);
    assert_eq!(m.dump(D, 6), [7, 7, 7, 7, 1, 2]);
}

#[test]
fn huff_8bit() {
    let mut m = Mock::default();
    // tree size byte 1 -> bitstream at +4+4; root node 0xC0 (both leaves), offset 0
    // leaves at root&~1 + 2: data 0x11 (bit 0), 0x22 (bit 1)
    let tree = [0x01, 0xC0, 0x11, 0x22];
    let mut d = vec![0x28, 4, 0, 0];
    d.extend_from_slice(&tree);
    // bits (MSB first): 0 1 1 0 -> 11 22 22 11
    d.extend_from_slice(&0x6000_0000u32.to_le_bytes());
    m.load(S, &d);
    run(0x13, &mut m, [S, D, 0, 0]);
    assert_eq!(m.dump(D, 4), [0x11, 0x22, 0x22, 0x11]);
}

#[test]
fn bitunpack_1_to_4() {
    let mut m = Mock::default();
    m.load(S, &[0b0000_0101]);
    m.write16(S + 0x10, 1);
    m.write8(S + 0x12, 1);
    m.write8(S + 0x13, 4);
    m.write32(S + 0x14, 3);
    run(0x10, &mut m, [S, D, S + 0x10, 0]);
    assert_eq!(m.read32(D), 0x0000_0404);
}

#[test]
fn diff_filters() {
    let mut m = Mock::default();
    m.load(S, &[0x81, 4, 0, 0, 1, 1, 1, 0xFF]);
    run(0x16, &mut m, [S, D, 0, 0]);
    assert_eq!(m.dump(D, 4), [1, 2, 3, 2]);
    run(0x17, &mut m, [S, D + 0x10, 0, 0]);
    assert_eq!(m.dump(D + 0x10, 4), [1, 2, 3, 2]);
    m.load(S + 0x20, &[0x82, 4, 0, 0, 0x00, 0x01, 0x00, 0x01]);
    run(0x18, &mut m, [S + 0x20, D + 0x20, 0, 0]);
    assert_eq!(m.read16(D + 0x20), 0x100);
    assert_eq!(m.read16(D + 0x22), 0x200);
}

#[test]
fn affine_sets() {
    let mut m = Mock::default();
    // Bg: origin 0, center 0, scale 0x100, angle 0
    m.write16(S + 12, 0x100);
    m.write16(S + 14, 0x100);
    run(0x0E, &mut m, [S, D, 1, 0]);
    assert_eq!(
        [
            m.read16(D),
            m.read16(D + 2),
            m.read16(D + 4),
            m.read16(D + 6)
        ],
        [0x100, 0, 0, 0x100]
    );
    m.write16(S + 16, 0x4000);
    run(0x0E, &mut m, [S, D, 1, 0]);
    assert_eq!(
        [
            m.read16(D),
            m.read16(D + 2),
            m.read16(D + 4),
            m.read16(D + 6)
        ],
        [0, 0xFF00, 0x100, 0]
    );
    // Obj: scale 0x100, angle 0, stride 2
    m.write16(S + 0x40, 0x100);
    m.write16(S + 0x42, 0x100);
    run(0x0F, &mut m, [S + 0x40, D + 0x80, 1, 2]);
    assert_eq!(m.dump(D + 0x80, 8), [0, 1, 0, 0, 0, 0, 0, 1]);
}

#[test]
fn ram_reset_and_misc() {
    let mut m = Mock::default();
    m.write32(0x0200_0100, 5);
    m.write32(0x0300_0100, 6);
    m.write32(0x0500_0000, 7);
    run(0x01, &mut m, [0x05, 0, 0, 0]);
    assert_eq!(m.read32(0x0200_0100), 0);
    assert_eq!(m.read32(0x0300_0100), 6);
    assert_eq!(m.read32(0x0500_0000), 0);
    run(0x01, &mut m, [0x80, 0, 0, 0]);
    assert_eq!(m.read16(0x0400_0000), 0x0080);
    let (cpu, _) = run(0x0D, &mut m, [0; 4]);
    assert_eq!(cpu.reg(0), 0xBAAE_187F);
    assert_eq!(run(0x25, &mut m, [0; 4]).0.reg(0), 1);
    assert_eq!(run(0x30, &mut m, [0; 4]).1, SwiOutcome::Unknown);
    m.write32(S + 4, 8000);
    // key 180 -> factor 1
    assert_eq!(run(0x1F, &mut m, [S, 180, 0, 0]).0.reg(0), 8000);
    assert_eq!(run(0x1F, &mut m, [S, 168, 0, 0]).0.reg(0), 4000);
}
