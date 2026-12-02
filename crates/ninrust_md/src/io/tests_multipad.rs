use super::*;

const D1: u32 = 0x03;
const C1: u32 = 0x09;

fn team_player() -> Io {
    let mut io = Io::new(false, true, false);
    io.attach_multipad(AdapterKind::TeamPlayer);
    io.write(C1, 0x60); // TH and TR are outputs
    io
}

fn set_th_tr(io: &mut Io, th: bool, tr: bool) {
    io.write(D1, u8::from(th) << 6 | u8::from(tr) << 5);
}

/// Reads the full sequence with the TR handshake; returns the 14 nibbles.
fn read_sequence(io: &mut Io) -> Vec<u8> {
    set_th_tr(io, true, true);
    set_th_tr(io, false, true);
    let mut out = Vec::new();
    let mut tr = true;
    for _ in 0..14 {
        let v = io.read(D1);
        assert_eq!(v >> 4 & 1 == 1, tr, "TL must mirror TR");
        out.push(v & 0x0F);
        tr = !tr;
        set_th_tr(io, false, tr);
    }
    out
}

#[test]
fn team_player_identifies_itself() {
    let mut io = team_player();
    let seq = read_sequence(&mut io);
    assert_eq!(&seq[..6], &[0x3, 0xF, 0, 0, 0, 0]);
}

#[test]
fn team_player_reads_four_pads() {
    let mut io = team_player();
    io.set_buttons(0, button::UP | button::START);
    io.set_buttons(1, button::A);
    io.set_buttons(2, button::RIGHT | button::B);
    io.set_buttons(3, button::C | button::LEFT | button::DOWN);
    let s = read_sequence(&mut io);
    assert_eq!(&s[6..8], &[0b1110, 0b0111]); // pad A: Up, Start
    assert_eq!(&s[8..10], &[0b1111, 0b1011]); // pad B: A
    assert_eq!(&s[10..12], &[0b0111, 0b1110]); // pad C: Right, B
    assert_eq!(&s[12..14], &[0b1001, 0b1101]); // pad D: Left+Down, C
}

#[test]
fn team_player_th_high_restarts_sequence() {
    let mut io = team_player();
    set_th_tr(&mut io, true, true);
    set_th_tr(&mut io, false, true);
    set_th_tr(&mut io, false, false);
    assert_eq!(io.read(D1) & 0x0F, 0xF);
    set_th_tr(&mut io, true, true);
    assert_eq!(io.read(D1) & 0x0F, 0x3);
}

#[test]
fn plain_games_ignore_extra_ports() {
    let mut io = Io::new(false, true, false);
    io.set_buttons(2, button::A);
    assert!(io.multipad().is_none());
    io.write(C1, 0x40);
    io.write(D1, 0x40);
    io.set_buttons(0, button::UP);
    assert_eq!(io.read(D1) & 0x0F, 0b1110);
    let mut w = StateWriter::new();
    io.save_multipad_state(&mut w);
    assert!(w.into_bytes().is_empty());
}

#[test]
fn four_way_play_selects_pad_through_port_two() {
    let mut io = Io::new(false, true, false);
    io.attach_multipad(AdapterKind::FourWayPlay);
    io.write(C1, 0x40);
    io.write(0x0B, 0x70);
    io.write(D1, 0x40);
    io.set_buttons(2, button::UP);
    io.set_buttons(3, button::DOWN);
    io.write(0x05, 0x20); // select pad 2
    assert_eq!(io.read(D1) & 0x0F, 0b1110);
    io.write(0x05, 0x30); // select pad 3
    assert_eq!(io.read(D1) & 0x0F, 0b1101);
    io.write(0x05, 0x70); // none
    assert_eq!(io.read(D1) & 0x0F, 0); // detection value
}

#[test]
fn multipad_state_roundtrip() {
    let mut io = team_player();
    io.set_buttons(3, 0x55);
    set_th_tr(&mut io, false, false);
    let mut w = StateWriter::new();
    io.save_multipad_state(&mut w);
    let bytes = w.into_bytes();
    let mut other = team_player();
    other
        .load_multipad_state(&mut StateReader::new(&bytes))
        .unwrap();
    assert_eq!(other.multipad(), io.multipad());
}

#[test]
fn detection_by_header() {
    assert_eq!(
        adapter_for("J4              ", "GM 00000000-00"),
        Some(AdapterKind::TeamPlayer)
    );
    assert_eq!(adapter_for("J6", "GM 00001-00"), None);
}

#[test]
fn four_way_play_detection_read() {
    let mut io = Io::new(false, true, false);
    io.attach_multipad(AdapterKind::FourWayPlay);
    io.write(0x0B, 0x7F);
    io.write(0x05, 0x7C); // probe: no pad selected
    io.write(C1, 0x40);
    io.write(D1, 0);
    assert_eq!(io.read(D1) & 0x03, 0); // Up and Down together: adapter id
    assert_eq!(
        adapter_for("J", "GM MK-1573-00"),
        Some(AdapterKind::FourWayPlay)
    );
}
