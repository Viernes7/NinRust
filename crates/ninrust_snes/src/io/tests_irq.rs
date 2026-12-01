//! Timer IRQ tests.

use super::CpuIo;

fn setup(mode: u8, h: u16, v: u16) -> CpuIo {
    let mut io = CpuIo::new();
    io.write(0x4207, h as u8);
    io.write(0x4208, (h >> 8) as u8);
    io.write(0x4209, v as u8);
    io.write(0x420A, (v >> 8) as u8);
    io.write(0x4200, mode << 4);
    io
}

#[test]
fn h_irq_every_line_when_crossing() {
    let mut io = setup(1, 100, 0);
    io.on_line(7, 225);
    assert!(!io.check_irq(90, 99, 7));
    assert!(io.check_irq(99, 103, 7));
    assert!(io.irq_line());
    assert!(!io.check_irq(103, 110, 7));
    assert_eq!(io.read(0x4211, 0) & 0x80, 0x80);
    assert!(!io.irq_line());
    io.on_line(8, 225);
    assert!(io.check_irq(100, 104, 8));
}

#[test]
fn v_irq_on_line_only() {
    let mut io = setup(2, 0, 50);
    io.on_line(49, 225);
    assert!(!io.check_irq(0, 20, 49));
    io.on_line(50, 225);
    assert!(io.check_irq(0, 20, 50));
}

#[test]
fn hv_irq_needs_both() {
    let mut io = setup(3, 60, 30);
    io.on_line(29, 225);
    assert!(!io.check_irq(50, 70, 29));
    io.on_line(30, 225);
    assert!(!io.check_irq(0, 59, 30));
    assert!(io.check_irq(59, 62, 30));
}

#[test]
fn disabled_mode_clears_flag() {
    let mut io = setup(1, 10, 0);
    io.on_line(1, 225);
    assert!(io.check_irq(5, 12, 1));
    io.write(0x4200, 0);
    assert!(!io.irq_line());
    assert!(!io.check_irq(5, 12, 2));
}
