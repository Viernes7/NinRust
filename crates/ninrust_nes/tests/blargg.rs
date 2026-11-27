//! Blargg NES test ROMs (status at $6000). Run with `-- --ignored`.

use ninrust_core::{InputState, System};
use ninrust_nes::Nes;

/// Runs `file` and returns (status, text); `None` when the ROM is missing.
fn run_rom(file: &str, max_frames: usize) -> Option<(u8, String)> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test_roms/nes/").to_owned() + file;
    let Ok(bytes) = std::fs::read(&path) else {
        println!("Skipping {file}: ROM not found at {path}");
        return None;
    };
    let mut nes = Nes::new_with_rom_bytes(file, &bytes).expect("valid ROM");
    let input = InputState::new();
    let mut reset_in: Option<u32> = None;
    let mut status = 0x80u8;
    for _ in 0..max_frames {
        nes.run_frame(&input);
        let sig = [nes.peek(0x6001), nes.peek(0x6002), nes.peek(0x6003)];
        if sig != [0xDE, 0xB0, 0x61] {
            continue;
        }
        status = nes.peek(0x6000);
        match status {
            0x80 => {}
            0x81 => match reset_in {
                None => reset_in = Some(6),
                Some(0) => {
                    nes.soft_reset();
                    reset_in = None;
                }
                Some(n) => reset_in = Some(n - 1),
            },
            _ => break,
        }
    }
    let text: Vec<u8> = (0x6004u16..0x7000)
        .map(|a| nes.peek(a))
        .take_while(|b| *b != 0)
        .collect();
    Some((status, String::from_utf8_lossy(&text).into_owned()))
}

fn check(file: &str, frames: usize) {
    let Some((status, text)) = run_rom(file, frames) else {
        return;
    };
    println!("{file}: status {status:#04X}\n{text}");
    assert_eq!(status, 0, "{file} failed:\n{text}");
}

#[test]
#[ignore]
fn all_instrs() {
    check("all_instrs.nes", 6000);
}

#[test]
#[ignore]
fn instr_timing() {
    check("instr_timing.nes", 3000);
}

#[test]
#[ignore]
fn ppu_vbl_nmi() {
    check("ppu_vbl_nmi.nes", 3000);
}

#[test]
#[ignore]
fn apu_test() {
    check("apu_test.nes", 3000);
}

#[test]
#[ignore]
fn cpu_interrupts() {
    check("cpu_interrupts.nes", 3000);
}

#[test]
#[ignore]
fn mmc3_1_clocking() {
    check("mmc3_1-clocking.nes", 3000);
}

#[test]
#[ignore]
fn mmc3_2_details() {
    check("mmc3_2-details.nes", 3000);
}

#[test]
#[ignore]
fn mmc3_3_a12_clocking() {
    check("mmc3_3-A12_clocking.nes", 3000);
}

#[test]
#[ignore]
fn mmc3_4_scanline_timing() {
    check("mmc3_4-scanline_timing.nes", 3000);
}

#[test]
#[ignore]
fn mmc3_5_mmc3() {
    check("mmc3_5-MMC3.nes", 3000);
}

/// `mmc3_6-MMC3_alt` tests the old MMC3A revision, which does not raise the
/// IRQ when the counter reloads to 0 after having reached 0 naturally. We
/// emulate the Sharp MMC3 revision (`mmc3_5-MMC3` passes), which does raise it,
/// so the ROM is expected to fail exactly at test #2 (result code 2).
#[test]
#[ignore]
fn mmc3_6_mmc3_alt() {
    let Some((status, text)) = run_rom("mmc3_6-MMC3_alt.nes", 3000) else {
        return;
    };
    println!(
        "mmc3_6-MMC3_alt.nes: status {status:#04X}
{text}"
    );
    assert_eq!(
        status, 2,
        "expected the MMC3A-only failure #2:
{text}"
    );
    assert!(
        text.contains("reloading to 0 due to counter naturally reaching 0"),
        "unexpected failure text:
{text}"
    );
}
