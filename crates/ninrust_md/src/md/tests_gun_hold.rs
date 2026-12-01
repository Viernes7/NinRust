//! Gun HV hold while the HV latch is disabled, and the per-game H32 offset.

use super::*;
use crate::bus::gun_h32_x_offset_mclk;
use ninrust_core::PointerState;

fn md_for(product: &[u8]) -> MegaDrive {
    let mut rom = vec![0u8; 0x2_0000];
    rom[0..4].copy_from_slice(&0x00FF_FFF0u32.to_be_bytes());
    rom[4..8].copy_from_slice(&0x200u32.to_be_bytes());
    rom[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    rom[0x180..0x180 + product.len()].copy_from_slice(product);
    rom[0x190..0x193].copy_from_slice(b"J  ");
    rom[0x1F0] = b'U';
    rom[0x200..0x204].copy_from_slice(&[0x60, 0xFE, 0x60, 0xFE]);
    MegaDrive::from_bytes(&rom).unwrap()
}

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
fn gun_hv_is_held_for_the_aimed_line_without_latch() {
    let mut md = md_for(b"GM T-95096-00");
    md.bus_mut().vdp.write_control(0x8C00); // H32, latch disabled
    md.bus.set_pointer(PointerState {
        x: 160,
        y: 100,
        on_screen: true,
        trigger: false,
        start: false,
    });
    run_to_line(&mut md, 100);
    // Offset 0 for LE1: mclk = 160 * 8 + 24 = 1304 -> H = 1304 / 20 = 65.
    let want = (100u16 << 8) | 65;
    for mclk in [0, 500, 1304, 2000, 3400] {
        assert_eq!(md.bus.vdp.read_hv(mclk), want, "mclk {mclk}");
    }
    assert!(md.bus.vdp.latched_hv().is_none());
    run_to_line(&mut md, 101);
    assert_eq!(md.bus.vdp.read_hv(0) >> 8, 101, "live counter again");
    assert_ne!(md.bus.vdp.read_hv(3000) & 0xFF, 65);
}

#[test]
fn h32_offset_is_chosen_per_game() {
    assert_eq!(gun_h32_x_offset_mclk("GM T-95136-00", ""), 440);
    assert_eq!(
        gun_h32_x_offset_mclk("", "LETHAL ENFORCERS II GUN FIGHTERS"),
        440
    );
    assert_eq!(
        gun_h32_x_offset_mclk("GM T-95096 -FF", "LETHAL ENFORCERS"),
        0
    );
    assert_eq!(md_for(b"GM T-95136-00").bus.gun_h32_x_offset, 440);
    assert_eq!(md_for(b"GM T-95096-00").bus.gun_h32_x_offset, 0);
}
