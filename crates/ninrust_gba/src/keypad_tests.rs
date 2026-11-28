use super::*;

#[test]
fn keyinput_is_active_low() {
    let mut k = Keypad::new();
    assert_eq!(k.read_io16(0x130), 0x03FF);
    k.set_pressed(0b01_0000_0001);
    assert_eq!(k.read_io16(0x130), 0x03FF & !0x101);
    k.write_io16(0x130, 0);
    assert_eq!(k.read_io16(0x130), 0x03FF & !0x101);
}

#[test]
fn irq_or_and_conditions() {
    let mut k = Keypad::new();
    k.write_io16(0x132, 0x4000 | 0b11);
    assert!(!k.irq_condition());
    k.set_pressed(0b01);
    assert!(k.irq_condition());
    k.write_io16(0x132, 0xC000 | 0b11);
    assert!(!k.irq_condition());
    k.set_pressed(0b11);
    assert!(k.irq_condition());
    k.write_io16(0x132, 0x8000 | 0b11);
    assert!(!k.irq_condition());
}

#[test]
fn byte_write_and_state() {
    let mut k = Keypad::new();
    k.write_io8(0x132, 0x03);
    k.write_io8(0x133, 0x40);
    assert_eq!(k.read_io16(0x132), 0x4003);
    k.set_pressed(2);
    let mut w = StateWriter::new();
    k.save_state(&mut w);
    let b = w.into_bytes();
    let mut j = Keypad::new();
    j.load_state(&mut StateReader::new(&b)).unwrap();
    assert!(j.irq_condition());
    assert_eq!(j.read_io16(0x132), 0x4003);
}
