//! Decode checks of the stub words.

use super::stub::*;

fn word(img: &[u8], a: u32) -> u32 {
    let a = a as usize;
    u32::from_le_bytes([img[a], img[a + 1], img[a + 2], img[a + 3]])
}

#[test]
fn listing_matches_image_and_decodes() {
    let img = bios_image();
    for &(addr, w, asm) in LISTING {
        assert_eq!(word(&img[..], addr), w, "{asm}");
        let cond = w >> 28;
        let class = (w >> 25) & 7;
        if asm.starts_with('b') && !asm.starts_with("bic") {
            assert_eq!(class, 0b101, "{asm}");
            let off = (((w & 0xFF_FFFF) << 8) as i32 >> 8) * 4;
            let target = (addr as i32 + 8 + off) as u32;
            let want = u32::from_str_radix(asm.rsplit("0x").next().unwrap(), 16).unwrap();
            assert_eq!(target, want, "{asm}");
        }
        if asm.starts_with("stmfd") || asm.starts_with("ldmfd") {
            assert_eq!(class, 0b100, "{asm}");
        }
        if asm.contains("ne ") {
            assert_eq!(cond, 1, "{asm}");
        } else if addr != 0x14 {
            assert_eq!(cond, 0xE, "{asm}");
        }
    }
    assert_eq!(word(&img[..], 0x00), 0xE3A0_F302);
    assert_eq!(0x02u32.rotate_right(6), 0x0800_0000);
    assert!(swi_needs_stub(4) && swi_needs_stub(5) && !swi_needs_stub(6));
    assert_eq!(stub_entry(5), Some(0x100));
}
