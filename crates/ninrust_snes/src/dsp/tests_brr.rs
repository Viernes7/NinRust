use super::brr::*;

fn block(header: u8, first: u8) -> [i16; 16] {
    let mut data = [0u8; 8];
    data[0] = first;
    let (mut p1, mut p2) = (0, 0);
    decode_block(header, &data, &mut p1, &mut p2)
}

#[test]
fn filter0_shifts_nibbles() {
    // range 4: (1 << 4) >> 1 = 8, (-1 << 4) >> 1 = -8
    let out = block(0x40, 0x1F);
    assert_eq!(&out[..2], &[8, -8]);
}

#[test]
fn filter1_uses_15_16_of_previous() {
    // first sample 8; second: 0 + 8 + ((-8) >> 4) = 7; third: 7 + (-7 >> 4 = -1) = 6
    let out = block(0x44, 0x10);
    assert_eq!(&out[..3], &[8, 7, 6]);
}

#[test]
fn filter2_hand_computed() {
    // s0 = 8; s1 = 8*2 + ((-24) >> 5 = -1) = 15
    // s2 = 15*2 + ((-45) >> 5 = -2) - 8 + (8 >> 4 = 0) = 20
    let out = block(0x48, 0x10);
    assert_eq!(&out[..3], &[8, 15, 20]);
}

#[test]
fn filter3_hand_computed() {
    // s0 = 8; s1 = 16 + ((-104) >> 6 = -2) = 14
    // s2 = 28 + ((-182) >> 6 = -3) - 8 + (24 >> 4 = 1) = 18
    let out = block(0x4C, 0x10);
    assert_eq!(&out[..3], &[8, 14, 18]);
}

#[test]
fn previous_two_samples_feed_next_block() {
    let (mut p1, mut p2) = (0, 16);
    let out = decode_block(0x48, &[0; 8], &mut p1, &mut p2);
    // 0 + 0 + 0 - 16 + (16 >> 4 = 1) = -15
    assert_eq!(out[0], -15);
}
