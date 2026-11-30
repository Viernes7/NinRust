//! Replay format tests (v1 compatibility and v2 pointer data).

use super::*;
use crate::input::{Button, PointerState};

/// Bytes produced by the v1 encoder (before pointer support) for `v1_replay`.
const V1_BYTES: [u8; 28] = [
    b'N', b'R', b'P', b'L', 1, 0, 1, 0, 4, 0, 0, 0, 4, 0, 0, 0, 1, 2, 3, 4, 0x01, 0x00, 0x02, 0x80,
    0x00, 0x00, 0x00, 0x00,
];

fn v1_replay() -> Replay {
    let mut r = Replay::new(1, vec![1, 2, 3, 4]);
    for mask in [0x0001u16, 0x8002, 0, 0] {
        let mut s = InputState::new();
        s.set_mask(0, mask);
        assert!(r.push(s));
    }
    r
}

fn pointer_replay() -> Replay {
    let mut r = Replay::new(2, vec![9]);
    let mut s = InputState::new();
    s.press(0, Button::A);
    assert!(r.push(s));
    s.set_pointer(PointerState {
        x: 300,
        y: 150,
        on_screen: true,
        trigger: true,
        start: false,
    });
    assert!(r.push(s));
    r
}

#[test]
fn no_pointer_encodes_identical_v1_bytes() {
    // Four frames of one player: 4 * 2 = 8 bytes after the 20-byte prefix.
    let bytes = v1_replay().encode();
    assert_eq!(bytes.len(), 28);
    assert_eq!(&bytes[..], &V1_BYTES[..]);
    assert_eq!(Replay::decode(&V1_BYTES[..]).unwrap(), v1_replay());
}

#[test]
fn v2_round_trip_with_pointer() {
    let r = pointer_replay();
    let bytes = r.encode();
    assert_eq!(bytes[4], 2);
    assert_eq!(bytes[7], 1);
    let back = Replay::decode(&bytes).unwrap();
    assert_eq!(back, r);
    let p = back.frame(1).map(|s| s.pointer()).unwrap();
    assert_eq!(
        (p.x, p.y, p.on_screen, p.trigger, p.start),
        (300, 150, true, true, false)
    );
    assert_eq!(
        back.frame(0).map(|s| s.pointer()),
        Some(PointerState::default())
    );
}

#[test]
fn rejects_unknown_flags_and_bad_sizes() {
    let good = pointer_replay().encode();
    let mut bad_header = good.clone();
    bad_header[7] = 2;
    assert!(Replay::decode(&bad_header).is_err());
    let mut v1_flags = v1_replay().encode();
    v1_flags[7] = 1;
    assert!(Replay::decode(&v1_flags).is_err());
    let mut bad_ptr = good.clone();
    let last = bad_ptr.len() - 1;
    bad_ptr[last] = 0x08;
    assert!(Replay::decode(&bad_ptr).is_err());
    assert!(Replay::decode(&good[..good.len() - 1]).is_err());
    let mut extra = good;
    extra.push(0);
    assert!(Replay::decode(&extra).is_err());
}
