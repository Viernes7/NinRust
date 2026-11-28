use super::*;
use crate::irq::{IRQ_TIMER0, IRQ_TIMER1};

fn start(t: &mut Timers, n: u32, reload: u16, ctrl: u16) {
    t.write_io16(0x100 + 4 * n, reload);
    t.write_io16(0x102 + 4 * n, ctrl | 0x80);
}

#[test]
fn prescaler_counts() {
    let mut t = Timers::new();
    start(&mut t, 0, 0, 1);
    t.step(63);
    assert_eq!(t.read_io16(0x100), 0);
    t.step(1);
    assert_eq!(t.read_io16(0x100), 1);
    t.step(64 * 9 + 10);
    assert_eq!(t.read_io16(0x100), 10);
    start(&mut t, 1, 0, 3);
    t.step(1024);
    assert_eq!(t.read_io16(0x104), 1);
}

#[test]
fn overflow_reload_and_irq() {
    let mut t = Timers::new();
    start(&mut t, 0, 0xFFF0, 0x40);
    let e = t.step(0x10);
    assert_eq!(e.overflows[0], 1);
    assert_eq!(e.irq, IRQ_TIMER0);
    assert_eq!(t.read_io16(0x100), 0xFFF0);
    start(&mut t, 2, 0xFFFF, 0);
    assert_eq!(t.step(1).irq, 0);
}

#[test]
fn multiple_overflows_in_one_step() {
    let mut t = Timers::new();
    start(&mut t, 0, 0xFF00, 0);
    let e = t.step(256 * 5 + 7);
    assert_eq!(e.overflows[0], 5);
    assert_eq!(t.read_io16(0x100), 0xFF07);
    assert_eq!(e.irq, 0);
}

#[test]
fn cascade() {
    let mut t = Timers::new();
    start(&mut t, 0, 0xFFFE, 0);
    start(&mut t, 1, 0xFFFE, 0x04 | 0x40);
    let e = t.step(2);
    assert_eq!(e.overflows, [1, 0, 0, 0]);
    assert_eq!(t.read_io16(0x104), 0xFFFF);
    let e = t.step(2);
    assert_eq!(e.overflows[1], 1);
    assert_eq!(e.irq, IRQ_TIMER1);
    assert_eq!(t.read_io16(0x104), 0xFFFE);
}

#[test]
fn restart_reloads_and_reload_write_does_not_touch_counter() {
    let mut t = Timers::new();
    start(&mut t, 0, 5, 0);
    t.step(3);
    t.write_io16(0x100, 100);
    assert_eq!(t.read_io16(0x100), 8);
    t.write_io16(0x102, 0);
    t.step(50);
    assert_eq!(t.read_io16(0x100), 8);
    t.write_io16(0x102, 0x80);
    assert_eq!(t.read_io16(0x100), 100);
}

#[test]
fn state_roundtrip() {
    let mut t = Timers::new();
    start(&mut t, 0, 7, 1);
    t.step(100);
    let mut w = StateWriter::new();
    t.save_state(&mut w);
    let b = w.into_bytes();
    let mut u = Timers::new();
    u.load_state(&mut StateReader::new(&b)).unwrap();
    assert_eq!(t.step(1000), u.step(1000));
    assert_eq!(t.read_io16(0x100), u.read_io16(0x100));
}
