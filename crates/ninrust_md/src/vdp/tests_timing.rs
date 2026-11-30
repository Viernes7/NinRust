//! Tests for line timing, interrupts, status and the HV counter.

use super::Vdp;

fn set_reg(v: &mut Vdp, reg: u16, val: u16) {
    v.write_control(0x8000 | (reg << 8) | val);
}

#[test]
fn vint_on_line_224_and_frame_done() {
    for (pal, total) in [(false, 262u32), (true, 313)] {
        let mut v = Vdp::new(pal);
        set_reg(&mut v, 1, 0x64);
        let mut vints = Vec::new();
        let mut done = 0;
        for n in 0..total {
            let ev = v.start_line();
            if ev.vint {
                vints.push(n);
                assert!(ev.z80_int);
            }
            if ev.frame_done {
                done += 1;
                assert_eq!(n, total - 1);
            }
        }
        assert_eq!(vints, vec![224]);
        assert_eq!(done, 1);
        assert_eq!(v.interrupt_level(), 6);
        v.int_ack(6);
        assert_eq!(v.interrupt_level(), 0);
    }
}

#[test]
fn hint_counter() {
    let mut v = Vdp::new(false);
    set_reg(&mut v, 0, 0x14);
    set_reg(&mut v, 1, 0x64);
    set_reg(&mut v, 10, 9);
    let mut lines = Vec::new();
    for n in 0..262u32 {
        if v.start_line().hint {
            lines.push(n);
        }
    }
    assert_eq!(&lines[..3], &[9, 19, 29]);
    assert!(lines.iter().all(|&l| l < 224));
}

#[test]
fn status_bits() {
    let mut v = Vdp::new(true);
    set_reg(&mut v, 1, 0x64);
    assert_eq!(v.read_status(0) & 0x3FF, 0x200 | 8 | 1);
    for _ in 0..=224 {
        v.start_line();
    }
    let s = v.read_status(0);
    assert_ne!(s & 0x80, 0, "vint flag");
    assert_ne!(s & 0x08, 0, "vblank");
    assert_ne!(v.read_status(3000) & 0x04, 0, "hblank");
}

#[test]
fn hv_counter_h40_and_h32() {
    let mut v = Vdp::new(false);
    for _ in 0..=10 {
        v.start_line();
    }
    set_reg(&mut v, 12, 0x81);
    assert_eq!(v.read_hv(0), 0x0A00);
    assert_eq!(v.read_hv(3419) & 0xFF, 0xFF);
    let mut seen = Vec::new();
    for m in 0..3420 {
        let h = v.read_hv(m) & 0xFF;
        if seen.last() != Some(&h) {
            seen.push(h);
        }
    }
    let at = seen.iter().position(|&h| h == 0xB6);
    assert!(at.is_some());
    assert_eq!(seen[at.unwrap_or(0) + 1], 0xE4);
    set_reg(&mut v, 12, 0x00);
    let mut seen = Vec::new();
    for m in 0..3420 {
        let h = v.read_hv(m) & 0xFF;
        if seen.last() != Some(&h) {
            seen.push(h);
        }
    }
    let at = seen.iter().position(|&h| h == 0x93);
    assert!(at.is_some());
    assert_eq!(seen[at.unwrap_or(0) + 1], 0xE9);
    assert_eq!(seen.last(), Some(&0xFF));
}

#[test]
fn v_counter_jumps() {
    let mut v = Vdp::new(false);
    for _ in 0..=0xEB {
        v.start_line();
    }
    assert_eq!(v.read_hv(0) >> 8, 0xE5);
    let mut p = Vdp::new(true);
    for _ in 0..=0x103 {
        p.start_line();
    }
    assert_eq!(p.read_hv(0) >> 8, 0xCA);
}

#[test]
fn h32_frame_is_stretched() {
    let mut v = Vdp::new(false);
    v.memory_mut().cram[0] = 0x0EEE;
    v.start_line();
    assert_eq!(v.frame().pixel(319, 0), v.frame().pixel(0, 0));
    assert_ne!(v.frame().pixel(319, 0), Some([0, 0, 0, 255]));
}
