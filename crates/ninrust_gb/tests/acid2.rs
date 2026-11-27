//! dmg-acid2 pixel comparison. Run with `-- --ignored`.

use ninrust_gb::bus::Bus;
use ninrust_gb::cartridge::Cartridge;
use ninrust_gb::cpu::Cpu;
use ninrust_gb::ppu::palette::DMG_SHADES;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test_roms/gb/");

#[test]
#[ignore]
fn dmg_acid2() {
    let (Ok(rom), Ok(reference)) = (
        std::fs::read(format!("{DIR}dmg-acid2.gb")),
        std::fs::read(format!("{DIR}dmg-acid2-reference.shades")),
    ) else {
        println!("Skipping: dmg-acid2 ROM or reference not found in {DIR}");
        return;
    };
    assert_eq!(reference.len(), 160 * 144, "unexpected reference size");
    let cart = Cartridge::new(&rom).expect("valid cartridge");
    let mut bus = Bus::new(cart, 48_000);
    let mut cpu = Cpu::new();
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
    for (i, &shade) in reference.iter().enumerate() {
        let (x, y) = ((i % 160) as u32, (i / 160) as u32);
        if frame.pixel(x, y) != Some(DMG_SHADES[usize::from(shade & 3)]) {
            diffs.push((x, y));
        }
    }
    if !diffs.is_empty() {
        println!(
            "{} pixels differ; first 10: {:?}",
            diffs.len(),
            &diffs[..diffs.len().min(10)]
        );
        let _ = std::fs::write(r"C:\tuyo_t\acid2_actual.ppm", frame.to_ppm());
    }
    assert!(
        diffs.is_empty(),
        "dmg-acid2 mismatch: {} pixels",
        diffs.len()
    );
}
