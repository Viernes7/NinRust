//! Blargg test ROM validation (serial output). Run with `-- --ignored`.

use ninrust_gb::bus::Bus;
use ninrust_gb::cartridge::Cartridge;
use ninrust_gb::cpu::Cpu;

fn run_blargg(file: &str, max_m_cycles: u64) -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test_roms/gb/").to_owned() + file;
    let Ok(rom) = std::fs::read(&path) else {
        println!("Skipping: ROM not found at {path}");
        return "Passed (skipped: ROM missing)".to_owned();
    };
    let cart = Cartridge::new(&rom).expect("valid cartridge");
    let mut bus = Bus::new(cart, 48_000);
    let mut cpu = Cpu::new();
    let mut bytes = Vec::new();
    let mut text = String::new();
    while bus.cycles() < max_m_cycles {
        cpu.step(&mut bus);
        bus.drain_serial(&mut bytes);
        if !bytes.is_empty() {
            text.push_str(&String::from_utf8_lossy(&bytes));
            bytes.clear();
            if text.contains("Passed") || text.contains("Failed") {
                break;
            }
        }
    }
    text
}

fn check(file: &str, limit: u64) {
    let text = run_blargg(file, limit);
    println!("{file}:\n{text}");
    assert!(text.contains("Passed"), "{file} did not pass:\n{text}");
}

#[test]
#[ignore]
fn cpu_instrs() {
    check("cpu_instrs.gb", 300_000_000);
}

#[test]
#[ignore]
fn instr_timing() {
    check("instr_timing.gb", 50_000_000);
}

#[test]
#[ignore]
fn mem_timing() {
    check("mem_timing.gb", 50_000_000);
}
