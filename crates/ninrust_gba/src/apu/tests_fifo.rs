use super::*;

fn on() -> Apu {
    let mut a = Apu::new(48_000);
    a.write_io8(0x84, 0x80);
    a
}

#[test]
fn push_widths_and_order() {
    let mut a = on();
    a.write_io32(0xA0, 0x0403_0201);
    a.write_io16(0xA0, 0x0605);
    a.write_io8(0xA0, 7);
    assert_eq!(a.fifo_a.len(), 7);
    a.write_io8(0x83, 0); // timer 0 for A (default)
    let mut seen = Vec::new();
    for _ in 0..7 {
        a.timer_overflow(0);
        seen.push(a.fifo_a.sample());
    }
    assert_eq!(seen, [1, 2, 3, 4, 5, 6, 7]);
    a.write_io32(0xA4, 0x8000_0000);
    assert_eq!(a.fifo_b.len(), 4);
}

#[test]
fn pop_and_dma_threshold() {
    let mut a = on();
    for i in 0..32u8 {
        a.write_io8(0xA0, i);
    }
    a.write_io8(0xA0, 99); // full: ignored
    assert_eq!(a.fifo_a.len(), 32);
    for _ in 0..15 {
        assert!(!a.timer_overflow(0).a);
    }
    assert_eq!(a.fifo_a.len(), 17);
    let r = a.timer_overflow(0);
    assert!(r.a);
    assert_eq!(a.fifo_a.len(), 16);
    assert_eq!(a.fifo_a.sample(), 15);
}

#[test]
fn fifo_reset_bit() {
    let mut a = on();
    a.write_io32(0xA0, 0x7F7F_7F7F);
    a.write_io32(0xA4, 0x7F7F_7F7F);
    a.timer_overflow(0);
    a.write_io8(0x83, 0x08);
    assert_eq!(a.fifo_a.len(), 0);
    assert_eq!(a.fifo_a.sample(), 0);
    assert_eq!(a.fifo_b.len(), 3);
    a.write_io8(0x83, 0x80);
    assert_eq!(a.fifo_b.len(), 0);
    assert_eq!(a.read_io8(0x83), 0);
}

#[test]
fn timer_select_routing() {
    let mut a = on();
    a.write_io32(0xA0, 0x0403_0201);
    a.write_io32(0xA4, 0x0403_0201);
    // A on timer 1, B on timer 0.
    a.write_io8(0x83, 0x04);
    let r = a.timer_overflow(0);
    assert_eq!(r, FifoDma { a: false, b: true });
    assert_eq!((a.fifo_a.len(), a.fifo_b.len()), (4, 3));
    let r = a.timer_overflow(1);
    assert_eq!(r, FifoDma { a: true, b: false });
    assert_eq!((a.fifo_a.len(), a.fifo_b.len()), (3, 3));
    // Both on timer 1.
    a.write_io8(0x83, 0x44);
    let r = a.timer_overflow(1);
    assert!(r.a && r.b);
    assert_eq!((a.fifo_a.len(), a.fifo_b.len()), (2, 2));
}
