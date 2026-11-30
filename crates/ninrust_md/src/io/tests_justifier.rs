use super::*;

const D2: u32 = 0x05;
const C2: u32 = 0x0B;

fn gun_io() -> Io {
    let mut io = Io::new(false, true, false);
    io.attach_justifier();
    io.write(C2, 0x60); // TH and TR are outputs
    io
}

#[test]
fn trigger_and_start_are_active_low() {
    let mut io = gun_io();
    io.write(D2, 0x00); // blue gun selected
    assert_eq!(io.read(D2) & 0x03, 0x03);
    io.justifier_mut().unwrap().set_buttons(true, false);
    assert_eq!(io.read(D2) & 0x03, 0x02);
    io.justifier_mut().unwrap().set_buttons(false, true);
    assert_eq!(io.read(D2) & 0x03, 0x01);
    io.justifier_mut().unwrap().set_buttons(true, true);
    assert_eq!(io.read(D2) & 0x03, 0x00);
}

#[test]
fn pink_gun_reads_unpressed() {
    let mut io = gun_io();
    io.justifier_mut().unwrap().set_buttons(true, true);
    io.write(D2, 0x20); // TR high: pink gun selected, not connected
    assert_eq!(io.read(D2) & 0x03, 0x03);
    io.write(D2, 0x00);
    assert_eq!(io.read(D2) & 0x03, 0x00);
}

#[test]
fn th_input_follows_sensor() {
    let mut io = Io::new(false, true, false);
    io.attach_justifier();
    io.write(C2, 0x00); // all inputs
    assert_eq!(io.read(D2) & 0x40, 0x40);
    io.justifier_mut().unwrap().set_sensor(true);
    assert_eq!(io.read(D2) & 0x40, 0);
}

#[test]
fn th_high_read_is_the_detection_value() {
    let mut io = gun_io();
    io.justifier_mut().unwrap().set_buttons(true, true);
    io.write(D2, 0x40); // TH high, TR low (blue gun)
    assert_eq!(
        io.read(D2) & 0x0F,
        0x00,
        "buttons are hidden while TH is high"
    );
    io.write(D2, 0x60); // TH high, TR high
    assert_eq!(io.read(D2) & 0x0F, 0x00);
}

#[test]
fn id_is_formed_by_both_th_levels() {
    let mut io = gun_io();
    io.write(D2, 0x40);
    let high = io.read(D2) & 0x0F;
    io.write(D2, 0x00);
    let low = io.read(D2) & 0x0F;
    // TH high: 0000; TH low idle: DATA3-2 low and DATA1-0 high.
    assert_eq!((high, low), (0x00, 0x03));
}

#[test]
fn th_low_read_keeps_data3_and_data2_low() {
    let mut io = gun_io();
    for (trigger, start) in [(false, false), (true, false), (false, true), (true, true)] {
        io.justifier_mut().unwrap().set_buttons(trigger, start);
        io.write(D2, 0x00);
        assert_eq!(io.read(D2) & 0x0C, 0, "DATA3-2 are tied low");
    }
}

#[test]
fn th_input_uses_the_written_th_level_for_buttons() {
    // Lethal Enforcers II drives control 0xB0: TH is an input and the data
    // latch bit 6 stays low, so the read returns the buttons.
    let mut io = Io::new(false, true, false);
    io.attach_justifier();
    io.write(C2, 0xB0);
    io.write(D2, 0x00);
    assert_eq!(io.read(D2), 0x43, "idle: TH pin high, TL/TR input pull-up");
    io.justifier_mut().unwrap().set_buttons(false, true);
    assert_eq!(io.read(D2) & 0x0F, 0x01);
    io.justifier_mut().unwrap().set_sensor(true);
    assert_eq!(io.read(D2) & 0x40, 0, "TH pin follows the light sensor");
}

#[test]
fn blue_gun_selection_follows_tr() {
    let mut io = gun_io();
    io.write(D2, 0x00);
    assert!(io.blue_gun_selected());
    io.write(D2, 0x20);
    assert!(!io.blue_gun_selected());
    io.write(C2, 0x40); // TR as an input floats and keeps the blue gun
    assert!(io.blue_gun_selected());
}

#[test]
fn detection_list() {
    assert!(is_justifier_game("GM T-95096-00", ""));
    assert!(is_justifier_game("GM T-95096 -FF", ""));
    assert!(is_justifier_game("GM T-95136-00", "X"));
    assert!(is_justifier_game(
        "GM 00000000-00",
        "LETHAL ENFORCERSII GUN FIGHTERS"
    ));
    assert!(!is_justifier_game("GM 00001009-00", "SONIC THE HEDGEHOG"));
}

#[test]
fn plain_pad_without_gun() {
    let mut io = Io::new(false, true, false);
    io.write(C2, 0x40);
    io.write(D2, 0x40);
    io.set_buttons(1, 0);
    assert!(io.justifier().is_none());
    assert_eq!(io.read(D2) & 0x3F, 0x3F);
}
