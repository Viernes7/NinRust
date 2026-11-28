use super::*;
use crate::cpu::bus::Access;
use crate::irq::{IRQ_DMA0, IRQ_DMA3};
use std::collections::BTreeMap;

#[derive(Default)]
struct Mock {
    mem: BTreeMap<u32, u8>,
    writes: Vec<(u32, u32, Access)>,
    reads: Vec<(u32, Access)>,
    starts: Vec<(usize, u32, u32, u32)>,
}

impl Mock {
    fn put16(&mut self, a: u32, v: u16) {
        self.mem.insert(a, v as u8);
        self.mem.insert(a + 1, (v >> 8) as u8);
    }
    fn get16(&self, a: u32) -> u16 {
        u16::from(*self.mem.get(&a).unwrap_or(&0))
            | u16::from(*self.mem.get(&(a + 1)).unwrap_or(&0)) << 8
    }
}

impl DmaBus for Mock {
    fn dma_read16(&mut self, a: u32, acc: Access) -> u16 {
        self.reads.push((a, acc));
        self.get16(a)
    }
    fn dma_read32(&mut self, a: u32, acc: Access) -> u32 {
        self.reads.push((a, acc));
        u32::from(self.get16(a)) | u32::from(self.get16(a + 2)) << 16
    }
    fn dma_write16(&mut self, a: u32, v: u16, acc: Access) {
        self.writes.push((a, v.into(), acc));
        self.put16(a, v);
    }
    fn dma_write32(&mut self, a: u32, v: u32, acc: Access) {
        self.writes.push((a, v, acc));
        self.put16(a, v as u16);
        self.put16(a + 2, (v >> 16) as u16);
    }
    fn dma_start(&mut self, ch: usize, s: u32, d: u32, c: u32) {
        self.starts.push((ch, s, d, c));
    }
}

fn setup(d: &mut Dma, n: u32, src: u32, dst: u32, count: u16, ctrl: u16) {
    let b = 0xB0 + 12 * n;
    d.write_io16(b, src as u16);
    d.write_io16(b + 2, (src >> 16) as u16);
    d.write_io16(b + 4, dst as u16);
    d.write_io16(b + 6, (dst >> 16) as u16);
    d.write_io16(b + 8, count);
    d.write_io16(b + 10, ctrl | 0x8000);
}

fn mock_with(n: u32) -> Mock {
    let mut m = Mock::default();
    for i in 0..n {
        m.put16(0x0200_0000 + i * 2, 0x1000 + i as u16);
    }
    m
}

#[test]
fn immediate_16bit_inc() {
    let mut d = Dma::new();
    let mut m = mock_with(4);
    setup(&mut d, 3, 0x0200_0000, 0x0300_0000, 4, 0);
    assert!(d.pending());
    assert_eq!(d.run(&mut m), 0);
    for i in 0..4 {
        assert_eq!(m.get16(0x0300_0000 + i * 2), 0x1000 + i as u16);
    }
    assert_eq!(m.starts, vec![(3, 0x0200_0000, 0x0300_0000, 4)]);
    assert_eq!(m.writes[0].2, Access::NonSeq);
    assert_eq!(m.writes[1].2, Access::Seq);
    assert!(!d.pending());
    assert_eq!(d.read_io16(0xDE) & 0x8000, 0);
}

#[test]
fn dec_and_fixed() {
    let mut d = Dma::new();
    let mut m = mock_with(3);
    setup(&mut d, 3, 0x0200_0004, 0x0300_0004, 3, 1 << 5 | 1 << 7);
    d.run(&mut m);
    assert_eq!(m.get16(0x0300_0004), 0x1002);
    assert_eq!(m.get16(0x0300_0000), 0x1000);
    let mut m = mock_with(3);
    let mut d = Dma::new();
    setup(&mut d, 3, 0x0200_0000, 0x0300_0000, 3, 2 << 5);
    d.run(&mut m);
    assert_eq!(m.get16(0x0300_0000), 0x1002);
    assert_eq!(m.get16(0x0300_0002), 0);
}

#[test]
fn word_transfer_and_zero_count() {
    let mut d = Dma::new();
    let mut m = mock_with(4);
    setup(&mut d, 3, 0x0200_0000, 0x0300_0000, 2, 0x400);
    d.run(&mut m);
    assert_eq!(m.writes.len(), 2);
    assert_eq!(m.writes[0].1, 0x1001_1000);
    let mut d = Dma::new();
    let mut m = Mock::default();
    setup(&mut d, 3, 0x0200_0000, 0x0300_0000, 0, 0);
    d.run(&mut m);
    assert_eq!(m.starts[0].3, 0x10000);
    let mut d = Dma::new();
    let mut m = Mock::default();
    setup(&mut d, 0, 0x0200_0000, 0x0300_0000, 0, 0);
    d.run(&mut m);
    assert_eq!(m.starts[0].3, 0x4000);
}

#[test]
fn repeat_vblank_and_dest_reload() {
    let mut d = Dma::new();
    let mut m = mock_with(2);
    setup(
        &mut d,
        2,
        0x0200_0000,
        0x0300_0000,
        2,
        1 << 12 | 1 << 9 | 3 << 5 | 1 << 14,
    );
    assert!(!d.pending());
    d.on_hblank();
    assert!(!d.pending());
    d.on_vblank();
    assert_eq!(d.run(&mut m), IRQ_DMA0 << 2);
    assert_ne!(d.read_io16(0xD2) & 0x8000, 0);
    assert!(!d.pending());
    d.on_vblank();
    d.run(&mut m);
    // dest reloaded: second burst wrote at the same place; source kept going.
    assert_eq!(m.writes[2].0, 0x0300_0000);
    assert_eq!(m.starts[1], (2, 0x0200_0004, 0x0300_0000, 2));
}

#[test]
fn fifo_mode() {
    let mut d = Dma::new();
    let mut m = mock_with(16);
    setup(
        &mut d,
        1,
        0x0200_0000,
        0x0400_00A0,
        1,
        3 << 12 | 1 << 9 | 1 << 10,
    );
    d.on_fifo_request(false, true);
    assert!(!d.pending());
    d.on_fifo_request(true, false);
    d.run(&mut m);
    assert_eq!(m.writes.len(), 4);
    assert!(m.writes.iter().all(|w| w.0 == 0x0400_00A0));
    assert_eq!(m.starts[0].3, 4);
    assert!(!d.pending());
    d.on_fifo_request(true, false);
    d.run(&mut m);
    assert_eq!(m.writes[4].1, 0x1009_1008);
}

#[test]
fn priority_irq_and_register_masks() {
    let mut d = Dma::new();
    let mut m = mock_with(2);
    setup(&mut d, 3, 0x0200_0000, 0x0300_0000, 1, 1 << 14);
    setup(&mut d, 1, 0x0200_0002, 0x0300_0010, 1, 0);
    assert_eq!(d.run(&mut m), 0);
    assert_eq!(m.starts[0].0, 1);
    assert_eq!(d.run(&mut m), IRQ_DMA3);
    assert_eq!(d.run(&mut m), 0);
    d.write_io16(0xB2, 0xFFFF);
    d.write_io16(0xB0, 0xFFFF);
    assert_eq!(d.channels[0].sad, 0x07FF_FFFF);
    assert_eq!(d.read_io16(0xB0), 0);
}

#[test]
fn bios_source_uses_latch() {
    let mut d = Dma::new();
    let mut m = mock_with(1);
    setup(&mut d, 3, 0x0200_0000, 0x0300_0000, 1, 0x400);
    d.run(&mut m);
    let reads = m.reads.len();
    setup(&mut d, 3, 0x0000_0000, 0x0300_0100, 1, 0x400);
    d.run(&mut m);
    assert_eq!(m.reads.len(), reads);
    assert_eq!(m.writes.last().unwrap().1, 0x0000_1000);
}

#[test]
fn state_roundtrip() {
    use ninrust_core::state_format::{StateReader, StateWriter};
    let mut d = Dma::new();
    setup(&mut d, 2, 0x0200_0000, 0x0300_0000, 5, 1 << 12);
    let mut w = StateWriter::new();
    d.save_state(&mut w);
    let b = w.into_bytes();
    let mut e = Dma::new();
    e.load_state(&mut StateReader::new(&b)).unwrap();
    e.on_vblank();
    assert!(e.pending());
    let mut m = mock_with(5);
    e.run(&mut m);
    assert_eq!(m.starts[0], (2, 0x0200_0000, 0x0300_0000, 5));
}
