use super::*;
use ninrust_core::{InputState, PointerState, System, decode_state, encode_state};

fn rom(product: &[u8]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x2_0000];
    rom[0..4].copy_from_slice(&0x00FF_FFF0u32.to_be_bytes());
    rom[4..8].copy_from_slice(&0x200u32.to_be_bytes());
    rom[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    rom[0x180..0x180 + product.len()].copy_from_slice(product);
    rom[0x190..0x193].copy_from_slice(b"J  ");
    rom[0x1F0] = b'U';
    rom[0x200..0x204].copy_from_slice(&[0x60, 0xFE, 0x60, 0xFE]); // bra.s self
    rom
}

fn gun_md() -> MegaDrive {
    MegaDrive::from_bytes(&rom(b"GM T-95136-00")).unwrap()
}

fn ptr(x: u16, y: u16, on: bool) -> PointerState {
    PointerState {
        x,
        y,
        on_screen: on,
        trigger: false,
        start: false,
    }
}

fn reg(md: &mut MegaDrive, r: u16, v: u16) {
    md.bus_mut().vdp.write_control(0x8000 | r << 8 | v);
}

/// Starts lines until `line` has begun (the gun hook runs like the scheduler).
fn run_to_line(md: &mut MegaDrive, line: u16) {
    for _ in 0..400 {
        md.bus.begin_line();
        md.bus.update_light_gun();
        if md.bus.vdp.current_line() == line {
            return;
        }
    }
    panic!("line not reached");
}

#[test]
fn latches_hv_h40_at_aimed_line_and_column() {
    let mut md = gun_md();
    reg(&mut md, 0, 0x02);
    reg(&mut md, 12, 0x81);
    md.bus.set_pointer(ptr(160, 100, true));
    run_to_line(&mut md, 100);
    // mclk = 160 * 8 + 24 = 1304 -> H = 1304 * 211 / 3420 = 80 (no H40 calibration)
    assert_eq!(md.bus.vdp.read_hv(3000), (100 << 8) | 80);
    assert_eq!(md.bus.io.read(0x05) & 0x40, 0);
    run_to_line(&mut md, 101);
    assert_eq!(md.bus.vdp.read_hv(3000), (100 << 8) | 80, "latch is held");
    assert_eq!(md.bus.io.read(0x05) & 0x40, 0x40, "TH pulse ended");
}

#[test]
fn latches_hv_h32() {
    let mut md = gun_md();
    reg(&mut md, 0, 0x02);
    reg(&mut md, 12, 0x00);
    md.bus.set_pointer(ptr(160, 50, true));
    run_to_line(&mut md, 50);
    // mclk = 160 * 8 + 24 + 440 (H32 calibration) = 1744 -> H = 1744 / 20 = 87
    assert_eq!(md.bus.vdp.read_hv(0), (50 << 8) | 87);
}

#[test]
fn no_latch_when_disabled_and_release_on_disable() {
    let mut md = gun_md();
    reg(&mut md, 12, 0x81);
    md.bus.set_pointer(ptr(160, 100, true));
    run_to_line(&mut md, 100);
    assert!(md.bus.vdp.latched_hv().is_none());
    assert_eq!(md.bus.vdp.read_hv(0) >> 8, 100);
    reg(&mut md, 0, 0x02);
    run_to_line(&mut md, 100); // next frame hit below
    md.bus.set_pointer(ptr(160, 120, true));
    run_to_line(&mut md, 120);
    assert!(md.bus.vdp.latched_hv().is_some());
    reg(&mut md, 0, 0x00);
    assert!(md.bus.vdp.latched_hv().is_none());
}

#[test]
fn level2_interrupt_needs_both_enables() {
    for (port_bit, vdp_bit, expect) in [(0x80, 0x08, 2), (0x00, 0x08, 0), (0x80, 0x00, 0)] {
        let mut md = gun_md();
        md.bus.io.write(0x0B, port_bit);
        reg(&mut md, 11, vdp_bit);
        md.bus.set_pointer(ptr(10, 30, true));
        run_to_line(&mut md, 30);
        assert_eq!(md.bus.vdp.interrupt_level(), expect);
        if expect == 2 {
            md.bus.vdp.int_ack(2);
            assert_eq!(md.bus.vdp.interrupt_level(), 0);
        }
    }
}

#[test]
fn off_screen_trigger_reaches_port_without_latch() {
    let mut md = gun_md();
    reg(&mut md, 0, 0x02);
    reg(&mut md, 11, 0x08);
    md.bus.io.write(0x0B, 0xE0); // TH/TR outputs plus TH interrupt
    md.bus.io.write(0x05, 0x00); // blue gun selected, TH low
    let mut p = ptr(0, 0, false);
    p.trigger = true;
    md.bus.set_pointer(p);
    run_to_line(&mut md, 100);
    assert!(md.bus.vdp.latched_hv().is_none());
    assert_eq!(md.bus.vdp.interrupt_level(), 0);
    assert_eq!(md.bus.io.read(0x05) & 1, 0, "DATA0 low: trigger pressed");
}

#[test]
fn off_screen_pointer_does_not_latch() {
    let mut md = gun_md();
    reg(&mut md, 0, 0x02);
    md.bus.io.write(0x0B, 0x80);
    reg(&mut md, 11, 0x08);
    md.bus.set_pointer(ptr(160, 100, false));
    run_to_line(&mut md, 100);
    assert!(md.bus.vdp.latched_hv().is_none());
    assert_eq!(md.bus.vdp.interrupt_level(), 0);
}

#[test]
fn gun_only_for_listed_games() {
    assert!(gun_md().bus.io.justifier().is_some());
    let other = MegaDrive::from_bytes(&rom(b"GM 00001009-00")).unwrap();
    assert!(other.bus.io.justifier().is_none());
}

#[test]
fn state_v2_round_trip_and_v1_loads() {
    let mut md = gun_md();
    reg(&mut md, 0, 0x02);
    md.bus.set_pointer(PointerState {
        trigger: true,
        ..ptr(160, 100, true)
    });
    run_to_line(&mut md, 100);
    let state = md.save_state();
    let mut other = gun_md();
    other.load_state(&state).unwrap();
    assert_eq!(other.bus.vdp.latched_hv(), md.bus.vdp.latched_hv());
    assert_eq!(other.bus.io.justifier(), md.bus.io.justifier());
    assert_eq!(other.save_state(), state);

    let (_, payload) = decode_state(&state, SystemKind::MegaDrive, md.rom_crc32()).unwrap();
    let v1 = encode_state(
        1,
        SystemKind::MegaDrive,
        md.rom_crc32(),
        &payload[..payload.len() - 15],
    );
    let mut old = gun_md();
    old.load_state(&v1).unwrap();
    assert!(old.bus.vdp.latched_hv().is_none());
    old.run_frame(&InputState::new());
}

#[test]
fn no_latch_while_the_pink_gun_is_selected() {
    let mut md = gun_md();
    reg(&mut md, 0, 0x02);
    reg(&mut md, 12, 0x81);
    md.bus.io.write(0x0B, 0x60);
    md.bus.io.write(0x05, 0x20); // TR high: pink gun, not connected
    md.bus.set_pointer(ptr(160, 100, true));
    run_to_line(&mut md, 100);
    assert_eq!(md.bus.vdp.latched_hv(), None);
    md.bus.io.write(0x05, 0x00); // blue gun selected again
    run_to_line(&mut md, 101);
    run_to_line(&mut md, 100);
    assert!(md.bus.vdp.latched_hv().is_some());
}

/// Latched H counter after aiming at column `x` of line 60 (`reg12` picks H40/H32).
fn latched_h(reg12: u16, x: u16) -> u16 {
    let mut md = gun_md();
    reg(&mut md, 0, 0x02);
    reg(&mut md, 12, reg12);
    md.bus.set_pointer(ptr(x, 60, true));
    run_to_line(&mut md, 60);
    md.bus.vdp.latched_hv().map_or(0xFFFF, |hv| hv & 0xFF)
}

#[test]
fn h32_latch_follows_the_pointer_and_is_calibrated() {
    // The first visible H32 pixel reads about 22 counts, like a real console.
    let h0 = latched_h(0x00, 0);
    assert!((21..=24).contains(&h0), "H at the left edge: {h0}");
    let mut last = h0;
    for x in (8..=296).step_by(8) {
        let h = latched_h(0x00, x);
        assert!(h > last, "H must grow with x ({x}: {h} <= {last})");
        last = h;
    }
    // 0.4 counts per image pixel (256 pixels over 320, two pixels per count).
    let span = latched_h(0x00, 296) - h0;
    assert!((117..=120).contains(&span), "span {span}");
}

#[test]
fn h40_latch_is_not_shifted() {
    // 160 * 8 + 24 = 1304 MCLK -> 80; the left edge reads about 1.
    assert_eq!(latched_h(0x81, 160), 80);
    assert_eq!(latched_h(0x81, 0), 1);
}
