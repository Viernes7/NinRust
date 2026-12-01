//! Protocol and arithmetic tests for the DSP-1.

use super::*;

pub fn send(d: &mut Dsp1, op: u8, params: &[i16]) {
    d.write_data(op);
    for p in params {
        for b in p.to_le_bytes() {
            d.write_data(b);
        }
    }
}

pub fn recv(d: &mut Dsp1, n: usize) -> Vec<i16> {
    (0..n)
        .map(|_| {
            let lo = d.read_data();
            let hi = d.read_data();
            i16::from_le_bytes([lo, hi])
        })
        .collect()
}

#[test]
fn protocol_states_and_status() {
    let mut d = Dsp1::new();
    assert_eq!(d.read_status(), 0x80);
    d.write_data(0x00);
    d.write_data(0x00);
    assert_eq!(d.read_status(), 0xC0, "high byte expected next");
    d.write_data(0x40);
    assert_eq!(d.read_status(), 0x80);
    for b in 0x4000i16.to_le_bytes() {
        d.write_data(b);
    }
    assert_eq!(d.read_status(), 0x80);
    assert_eq!(d.read_data(), 0x00);
    assert_eq!(d.read_status(), 0xC0);
    assert_eq!(d.read_data(), 0x20);
    assert_eq!(d.read_status(), 0x80);
    assert_eq!(d.read_data(), 0, "no result pending");
}

#[test]
fn new_command_interrupts_pending_output() {
    let mut d = Dsp1::new();
    send(&mut d, 0x00, &[0x4000, 0x4000]);
    send(&mut d, 0x00, &[0x2000, 0x4000]);
    assert_eq!(recv(&mut d, 1), vec![0x1000]);
}

#[test]
fn counts_match_table() {
    let mut d = Dsp1::new();
    for op in 0..=0x3Fu8 {
        if let Some((_, n_in, n_out)) = table::lookup(op) {
            if n_out == 0 || n_out > 8 {
                continue;
            }
            d.reset();
            send(&mut d, op, &vec![0; n_in as usize]);
            assert_eq!(d.phase, Phase::Output, "op {op:02X}");
            let _ = recv(&mut d, n_out as usize);
        }
    }
}

#[test]
fn multiply_signed() {
    let mut d = Dsp1::new();
    send(&mut d, 0x00, &[0x4000, 0x4000]);
    assert_eq!(recv(&mut d, 1), vec![0x2000]);
    send(&mut d, 0x00, &[-0x4000, 0x4000]);
    assert_eq!(recv(&mut d, 1), vec![-0x2000]);
    send(&mut d, 0x20, &[0x4000, 0x4000]);
    assert_eq!(recv(&mut d, 1), vec![0x2001]);
}

fn decode(m: i16, e: i16) -> f64 {
    m as f64 * 2f64.powi(e as i32)
}

#[test]
fn inverse_powers_of_two_exact_and_intermediate() {
    for e in -4i16..=4 {
        let (m, ex) = cmds::inverse(0x4000, e);
        assert_eq!(decode(m, ex), 1.0 / decode(0x4000, e));
    }
    for c in [0x4001i16, 0x5000, 0x6543, 0x7FFF, 0x0123, -0x3000] {
        let mut d = Dsp1::new();
        send(&mut d, 0x10, &[c, 2]);
        let r = recv(&mut d, 2);
        let want = 1.0 / decode(c, 2);
        let got = decode(r[0], r[1]);
        assert!(
            ((got - want) / want).abs() < 1e-3,
            "c={c:#x} got={got} want={want}"
        );
    }
}

#[test]
fn triangle_angles() {
    let mut d = Dsp1::new();
    for (ang, sin, cos) in [
        (0i16, 0, 0x1000),
        (0x4000, 0x1000, 0),
        (-0x8000, 0, -0x1000),
    ] {
        send(&mut d, 0x04, &[ang, 0x1000]);
        let r = recv(&mut d, 2);
        assert!((r[0] - sin).abs() <= 1, "sin {ang}: {r:?}");
        assert!((r[1] - cos).abs() <= 1, "cos {ang}: {r:?}");
    }
}

#[test]
fn rotate_ninety_degrees() {
    let mut d = Dsp1::new();
    send(&mut d, 0x0C, &[0x4000, 0x1000, 0]);
    let r = recv(&mut d, 2);
    assert!(r[0].abs() <= 1 && (r[1] + 0x1000).abs() <= 1, "{r:?}");
}

#[test]
fn radius_range_distance() {
    let mut d = Dsp1::new();
    send(&mut d, 0x08, &[3, 4, 0]);
    assert_eq!(recv(&mut d, 2), vec![50, 0]);
    send(&mut d, 0x28, &[3, 4, 12]);
    assert_eq!(recv(&mut d, 1), vec![13]);
}

#[test]
fn unknown_opcode_is_ignored() {
    let mut d = Dsp1::new();
    d.write_data(0x3F);
    assert_eq!(d.phase, Phase::Command);
}

#[test]
fn rom_dump_returns_zeros() {
    let mut d = Dsp1::new();
    send(&mut d, 0x1F, &[0]);
    assert_eq!(recv(&mut d, 1024), vec![0; 1024]);
    assert_eq!(d.read_status(), 0x80);
    assert_eq!(d.phase, Phase::Command);
}

#[test]
fn state_roundtrip() {
    let mut d = Dsp1::new();
    send(&mut d, 0x02, &[100, 200, 50, 0x40, 0x80, 0x1000, 0x2000]);
    let _ = recv(&mut d, 1);
    let mut w = StateWriter::new();
    d.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut e = Dsp1::new();
    let mut r = StateReader::new(&bytes);
    assert!(e.load_state(&mut r).is_ok());
    assert_eq!(recv(&mut d, 3), recv(&mut e, 3));
}
