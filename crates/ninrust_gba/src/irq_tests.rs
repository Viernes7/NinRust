use super::*;

#[test]
fn request_and_acknowledge() {
    let mut i = Irq::new();
    i.request(IRQ_VBLANK | IRQ_TIMER1);
    assert_eq!(i.if_(), IRQ_VBLANK | IRQ_TIMER1);
    i.write_io16(0x202, IRQ_VBLANK);
    assert_eq!(i.read_io16(0x202), IRQ_TIMER1);
    i.write_io8(0x202, 0x10);
    assert_eq!(i.if_(), 0);
}

#[test]
fn ime_gating_and_wake() {
    let mut i = Irq::new();
    i.write_io16(0x200, IRQ_HBLANK);
    i.request(IRQ_HBLANK);
    assert!(i.wake());
    assert!(!i.pending());
    i.write_io16(0x208, 1);
    assert!(i.pending());
    i.request(IRQ_VBLANK);
    i.write_io16(0x202, IRQ_HBLANK);
    assert!(!i.wake());
    assert!(!i.pending());
}

#[test]
fn byte_writes_merge_and_state_roundtrip() {
    let mut i = Irq::new();
    i.write_io8(0x200, 0x01);
    i.write_io8(0x201, 0x20);
    assert_eq!(i.ie(), 0x2001);
    i.write_io8(0x208, 1);
    i.request(IRQ_GAMEPAK);
    let mut w = StateWriter::new();
    i.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut j = Irq::new();
    j.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!((j.ie(), j.if_(), j.ime()), (0x2001, IRQ_GAMEPAK, true));
    assert!(j.pending());
}
