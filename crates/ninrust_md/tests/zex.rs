//! ZEXDOC / ZEXALL exerciser harness (slow; run with `--release -- --ignored`).

use ninrust_md::z80::{Z80, Z80Bus};
use std::path::PathBuf;
use std::time::Instant;

struct CpmBus {
    mem: Vec<u8>,
}

impl Z80Bus for CpmBus {
    fn read(&mut self, addr: u16) -> u8 {
        self.mem[addr as usize]
    }
    fn write(&mut self, addr: u16, value: u8) {
        self.mem[addr as usize] = value;
    }
    fn port_in(&mut self, _port: u16) -> u8 {
        0xFF
    }
    fn port_out(&mut self, _port: u16, _value: u8) {}
    fn int_line(&self) -> bool {
        false
    }
}

fn rom_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test_roms/md/zexall")
        .join(name)
}

/// Runs a CP/M .com program and returns its console output.
fn run_com(name: &str) -> Option<String> {
    let program = std::fs::read(rom_path(name)).ok()?;
    let mut bus = CpmBus {
        mem: vec![0; 0x10000],
    };
    bus.mem[0x100..0x100 + program.len()].copy_from_slice(&program);
    bus.mem[0x0005] = 0xC9;
    bus.mem[6] = 0x00;
    bus.mem[7] = 0xFE;
    let mut cpu = Z80::new();
    cpu.reset();
    cpu.regs_mut().pc = 0x0100;
    cpu.regs_mut().sp = 0xFE00;
    let mut out = String::new();
    loop {
        match cpu.pc() {
            0x0000 => break,
            0x0005 => {
                let c = cpu.regs().c;
                if c == 2 {
                    out.push(char::from(cpu.regs().e));
                } else if c == 9 {
                    let mut addr = cpu.regs().de();
                    loop {
                        let ch = bus.read(addr);
                        if ch == b'$' {
                            break;
                        }
                        out.push(char::from(ch));
                        addr = addr.wrapping_add(1);
                    }
                }
            }
            _ => {}
        }
        cpu.step(&mut bus);
    }
    Some(out)
}

fn check(name: &str) {
    let start = Instant::now();
    let Some(out) = run_com(name) else {
        eprintln!("{name} not found; skipping");
        return;
    };
    println!("{out}");
    println!("{name} finished in {:?}", start.elapsed());
    assert!(!out.contains("ERROR"), "{name} reported errors");
    assert!(out.contains("Tests complete"), "{name} did not complete");
}

#[test]
#[ignore]
fn zexdoc() {
    check("zexdoc.com");
}

#[test]
#[ignore]
fn zexall() {
    check("zexall.com");
}
