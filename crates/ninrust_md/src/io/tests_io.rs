use super::*;

const D1: u32 = 0x03;
const C1: u32 = 0x09;

fn th(io: &mut Io, high: bool) {
    io.write(D1, if high { 0x40 } else { 0 });
}

#[test]
fn version_register() {
    assert_eq!(Io::new(false, true, false).read(1), 0xA0);
    assert_eq!(Io::new(true, true, false).read(1), 0xE0);
    assert_eq!(Io::new(false, false, false).read(1), 0x20);
}

#[test]
fn three_button_th_high_and_low() {
    let mut io = Io::new(false, true, false);
    io.write(C1, 0x40);
    io.set_buttons(0, button::UP | button::C | button::START);
    th(&mut io, true);
    assert_eq!(io.read(D1), 0b0101_1110 & 0x7F);
    th(&mut io, false);
    // TH=0: ? 0 Start A 0 0 D U with Start pressed, Up pressed.
    assert_eq!(io.read(D1), 0b0001_0000 | 0b10);
    io.set_buttons(0, button::A | button::DOWN | button::LEFT);
    assert_eq!(io.read(D1), 0b0010_0001);
    th(&mut io, true);
    assert_eq!(io.read(D1), 0x40 | 0x30 | 0b1001);
}

#[test]
fn control_register_roundtrip_and_th_irq_bit() {
    let mut io = Io::new(false, true, false);
    io.write(0x0B, 0xC0);
    assert_eq!(io.read(0x0B), 0xC0);
    assert!(io.th_interrupt_enabled(1));
    assert!(!io.th_interrupt_enabled(0));
}

fn pulse(io: &mut Io) {
    th(io, false);
    th(io, true);
}

#[test]
fn six_button_sequence_and_timeout() {
    let mut io = Io::new(false, true, true);
    io.write(C1, 0x40);
    io.set_buttons(0, button::X | button::MODE | button::START | button::A);
    th(&mut io, true); // c = 1 (control write dropped TH first)
    pulse(&mut io); // c = 2
    th(&mut io, false);
    assert_eq!(io.read(D1) & 0x0F, 0x03); // c == 2: D U released
    th(&mut io, true); // c = 3
    th(&mut io, false);
    assert_eq!(io.read(D1) & 0x0F, 0); // six-button ID
    assert_eq!(io.read(D1) & 0x30, 0); // Start and A pressed
    th(&mut io, true); // c = 4
    assert_eq!(io.read(D1), 0x40 | 0x30 | 0b0011); // X, Mode pressed
    th(&mut io, false);
    assert_eq!(io.read(D1) & 0x0F, 0x0F);
    // Timeout restarts the counter.
    io.tick(SIX_BUTTON_TIMEOUT_CYCLES);
    th(&mut io, true);
    assert_eq!(io.read(D1) & 0x0F, 0x0F); // plain C B R L D U again
}

#[test]
fn state_roundtrip() {
    let mut io = Io::new(true, true, true);
    io.write(C1, 0x40);
    io.set_buttons(0, 0x5A5);
    pulse(&mut io);
    let mut w = StateWriter::new();
    io.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut other = Io::new(true, true, true);
    other.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert_eq!(io, other);
}
