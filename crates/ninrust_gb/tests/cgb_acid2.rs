//! cgb-acid2 pixel comparison (Game Boy Color mode). Run with `-- --ignored`.
//!
//! The reference `cgb-acid2-reference.rgb` holds 160x144 RGB888 pixels
//! converted from the project's `reference.png`; colours use the same
//! RGB555 expansion `(c << 3) | (c >> 2)` as the core.

use ninrust_gb::Model;
use ninrust_gb::bus::Bus;
use ninrust_gb::cartridge::Cartridge;
use ninrust_gb::cpu::Cpu;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test_roms/gb/");

#[test]
#[ignore]
fn cgb_acid2() {
    let (Ok(rom), Ok(reference)) = (
        std::fs::read(format!("{DIR}cgb-acid2.gbc")),
        std::fs::read(format!("{DIR}cgb-acid2-reference.rgb")),
    ) else {
        println!("Skipping: cgb-acid2 ROM or reference not found in {DIR}");
        return;
    };
    assert_eq!(reference.len(), 160 * 144 * 3, "unexpected reference size");
    let cart = Cartridge::new(&rom).expect("valid cartridge");
    let mut bus = Bus::with_model(cart, 48_000, Model::Cgb);
    let mut cpu = Cpu::for_model(Model::Cgb);
    let mut frames = 0;
    while frames < 60 && bus.cycles() < 20_000_000 {
        cpu.step(&mut bus);
        if bus.ppu_mut().take_frame_ready() {
            frames += 1;
        }
    }
    assert_eq!(frames, 60, "did not reach 60 frames");
    let frame = bus.ppu().frame();
    let mut diffs = Vec::new();
    for (i, rgb) in reference.chunks_exact(3).enumerate() {
        let (x, y) = ((i % 160) as u32, (i / 160) as u32);
        let expected = [rgb[0], rgb[1], rgb[2], 0xFF];
        if frame.pixel(x, y) != Some(expected) {
            diffs.push((x, y));
        }
    }
    if !diffs.is_empty() {
        println!(
            "{} pixels differ; first 10: {:?}",
            diffs.len(),
            &diffs[..diffs.len().min(10)]
        );
        let _ = std::fs::write(r"C:\tuyo_t\cgb_acid2_actual.ppm", frame.to_ppm());
    }
    assert!(
        diffs.is_empty(),
        "cgb-acid2 mismatch: {} pixels",
        diffs.len()
    );
}
