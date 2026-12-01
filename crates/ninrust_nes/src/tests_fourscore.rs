//! Four Score serial protocol, header detection and player counts.

use ninrust_core::state_format::{StateReader, StateWriter};
use ninrust_core::{Button, InputState, System};

use crate::Nes;
use crate::joypad::Joypads;

fn input() -> InputState {
    let mut i = InputState::new();
    i.press(0, Button::A);
    i.press(1, Button::B);
    i.press(2, Button::Select);
    i.press(3, Button::Start);
    i
}

fn pads(four: bool) -> Joypads {
    let mut j = Joypads::new();
    j.set_four_score(four);
    j.set_input(&input());
    j.write_strobe(1);
    j.write_strobe(0);
    j
}

fn bits(j: &mut Joypads, port: usize, n: usize) -> Vec<u8> {
    (0..n).map(|_| j.read(port)).collect()
}

#[test]
fn port0_sequence_has_pads_1_3_and_signature() {
    let mut j = pads(true);
    let b = bits(&mut j, 0, 26);
    assert_eq!(b[..8], [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(b[8..16], [0, 0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(b[16..24], [0, 0, 0, 1, 0, 0, 0, 0]);
    assert_eq!(b[24..], [1, 1]);
}

#[test]
fn port1_sequence_has_pads_2_4_and_signature() {
    let mut j = pads(true);
    let b = bits(&mut j, 1, 25);
    assert_eq!(b[..8], [0, 1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(b[8..16], [0, 0, 0, 1, 0, 0, 0, 0]);
    assert_eq!(b[16..24], [0, 0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(b[24], 1);
}

#[test]
fn without_four_score_ninth_read_is_one() {
    let mut j = pads(false);
    let b = bits(&mut j, 0, 10);
    assert_eq!(b, [1, 0, 0, 0, 0, 0, 0, 0, 1, 1]);
    let b = bits(&mut j, 1, 10);
    assert_eq!(b, [0, 1, 0, 0, 0, 0, 0, 0, 1, 1]);
}

#[test]
fn state_round_trip_keeps_position() {
    let mut j = pads(true);
    bits(&mut j, 0, 10);
    let mut w = StateWriter::new();
    j.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut k = Joypads::new();
    k.set_four_score(true);
    assert!(k.load_state(&mut StateReader::new(&bytes)).is_ok());
    assert_eq!(bits(&mut k, 0, 14), bits(&mut j, 0, 14));
}

#[test]
fn disabled_state_is_unchanged_in_size() {
    let j = pads(false);
    let mut w = StateWriter::new();
    j.save_state(&mut w);
    assert_eq!(w.into_bytes().len(), 7);
}

fn rom(byte7: u8, byte15: u8) -> Vec<u8> {
    let mut r = vec![0u8; 16];
    r[..4].copy_from_slice(b"NES\x1A");
    r[4] = 1;
    r[5] = 1;
    r[7] = byte7;
    r[15] = byte15;
    r.extend(std::iter::repeat_n(0xEA, 0x4000));
    r.extend(std::iter::repeat_n(0, 0x2000));
    r
}

#[test]
fn header_byte_15_selects_four_players() {
    let nes2 = Nes::new_with_rom_bytes("a.nes", &rom(0x08, 0x02)).expect("rom");
    assert_eq!(nes2.players(), 4);
    let other = Nes::new_with_rom_bytes("b.nes", &rom(0x08, 0x01)).expect("rom");
    assert_eq!(other.players(), 2);
    let ines1 = Nes::new_with_rom_bytes("c.nes", &rom(0x00, 0x02)).expect("rom");
    assert_eq!(ines1.players(), 2);
}

#[test]
#[ignore = "needs the user's MicroMages.nes"]
fn micro_mages_has_four_players() {
    let path = r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\Games_nes\MicroMages.nes";
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let nes = Nes::new_with_rom_bytes("MicroMages.nes", &bytes).expect("rom");
    assert_eq!(nes.players(), 4);
}
