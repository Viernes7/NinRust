//! nestest.nes trace comparison against nestest.log (run with `--ignored`).

use ninrust_nes::cpu::bus::{CpuBus, InterruptLines};
use ninrust_nes::cpu::{Cpu, Registers};

/// Flat bus: 2 KiB RAM mirrored to $1FFF, 16 KiB PRG at $8000 and $C000.
struct FlatBus {
    ram: [u8; 0x800],
    prg: Vec<u8>,
}

impl CpuBus for FlatBus {
    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x1FFF => self.ram[usize::from(addr & 0x7FF)],
            0x8000..=0xFFFF => self
                .prg
                .get(usize::from(addr & 0x3FFF))
                .copied()
                .unwrap_or(0),
            _ => 0,
        }
    }

    fn write(&mut self, addr: u16, value: u8) {
        if addr < 0x2000 {
            self.ram[usize::from(addr & 0x7FF)] = value;
        }
    }

    fn interrupts(&self) -> InterruptLines {
        InterruptLines::default()
    }

    fn acknowledge_nmi(&mut self) {}
}

fn field(line: &str, key: &str) -> String {
    let start = line.find(key).map(|i| i + key.len()).unwrap_or(0);
    line[start..]
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string()
}

fn state_line(regs: &Registers, cycles: u64) -> String {
    format!(
        "{:04X} A:{:02X} X:{:02X} Y:{:02X} P:{:02X} SP:{:02X} CYC:{}",
        regs.pc, regs.a, regs.x, regs.y, regs.p, regs.sp, cycles
    )
}

#[test]
#[ignore]
fn nestest_trace_matches() {
    let dir = format!("{}/../../test_roms/nes/", env!("CARGO_MANIFEST_DIR"));
    let (Ok(rom), Ok(log)) = (
        std::fs::read(format!("{dir}nestest.nes")),
        std::fs::read_to_string(format!("{dir}nestest.log")),
    ) else {
        println!("nestest.nes / nestest.log not found; skipping");
        return;
    };
    let prg = rom.get(16..16 + 0x4000).unwrap_or(&[]).to_vec();
    let mut bus = FlatBus {
        ram: [0; 0x800],
        prg,
    };
    let mut cpu = Cpu::new();
    {
        let r = cpu.registers_mut();
        r.pc = 0xC000;
        r.sp = 0xFD;
        r.p = 0x24;
    }
    cpu.set_cycles(7);
    let mut matched = 0;
    for (n, line) in log.lines().enumerate() {
        let r = cpu.registers();
        let ok = line.get(0..4) == Some(&format!("{:04X}", r.pc))
            && field(line, "A:") == format!("{:02X}", r.a)
            && field(line, "X:") == format!("{:02X}", r.x)
            && field(line, "Y:") == format!("{:02X}", r.y)
            && field(line, "P:") == format!("{:02X}", r.p)
            && field(line, "SP:") == format!("{:02X}", r.sp)
            && field(line, "CYC:") == cpu.cycles().to_string();
        assert!(
            ok,
            "mismatch at line {}\nexpected: {line}\nactual:   {}",
            n + 1,
            state_line(r, cpu.cycles())
        );
        cpu.step(&mut bus);
        matched += 1;
    }
    println!("nestest: {matched} lines matched");
    assert_eq!(matched, 8991);
}
