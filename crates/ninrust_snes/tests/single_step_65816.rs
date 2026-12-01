//! SingleStepTests 65816 runner (ignored by default; needs `test_roms/snes/65816`).
//!
//! Each `XX.e.json.gz` / `XX.n.json.gz` file is read and checked one at a time so the
//! multi-gigabyte suite is never held in memory. Registers and RAM must match
//! exactly; the number, kind and address of bus cycles are compared and reported.

use flate2::read::GzDecoder;
use ninrust_snes::cpu::{Cpu, CpuBus, Regs};
use serde_json::Value;
use std::io::Read;
use std::path::PathBuf;

struct Bus {
    mem: Vec<u8>,
    touched: Vec<u32>,
    log: Vec<(char, u32)>,
}

impl CpuBus for Bus {
    fn read(&mut self, addr: u32) -> u8 {
        self.log.push(('r', addr));
        self.mem[addr as usize]
    }
    fn write(&mut self, addr: u32, value: u8) {
        self.log.push(('w', addr));
        self.touched.push(addr);
        self.mem[addr as usize] = value;
    }
    fn idle(&mut self) {
        self.log.push(('i', 0));
    }
    fn nmi_pending(&mut self) -> bool {
        false
    }
    fn irq_line(&self) -> bool {
        false
    }
}

fn num(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn regs_of(v: &Value) -> Regs {
    Regs {
        a: num(v, "a") as u16,
        x: num(v, "x") as u16,
        y: num(v, "y") as u16,
        s: num(v, "s") as u16,
        d: num(v, "d") as u16,
        db: num(v, "dbr") as u8,
        pb: num(v, "pbr") as u8,
        pc: num(v, "pc") as u16,
        p: num(v, "p") as u8,
        e: num(v, "e") != 0,
    }
}

fn ram_pairs(v: &Value) -> Vec<(u32, u8)> {
    let mut out = Vec::new();
    for e in v.get("ram").and_then(Value::as_array).into_iter().flatten() {
        if let Some(pair) = e.as_array() {
            let a = pair.first().and_then(Value::as_u64).unwrap_or(0);
            let b = pair.get(1).and_then(Value::as_u64).unwrap_or(0);
            out.push((a as u32, b as u8));
        }
    }
    out
}

/// Cycle kind expected by the test: `r`/`w` when VDA, VPA or VPB is active, else idle.
fn expected_cycles(v: &Value) -> Vec<(char, u32)> {
    let mut out = Vec::new();
    for c in v
        .get("cycles")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(c) = c.as_array() else { continue };
        let addr = c.first().and_then(Value::as_u64).unwrap_or(0) as u32;
        let flags: Vec<char> = c
            .get(2)
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .collect();
        let active = flags.iter().take(3).any(|f| *f != '-');
        let kind = if !active {
            'i'
        } else if flags.get(3) == Some(&'w') {
            'w'
        } else {
            'r'
        };
        out.push((kind, if kind == 'i' { 0 } else { addr }));
    }
    out
}

#[test]
#[ignore]
fn single_step_65816() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test_roms/snes/65816");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        eprintln!("skipped: {} not found", dir.display());
        return;
    };
    let mut files: Vec<PathBuf> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(".json.gz"))
        .collect();
    files.sort();
    let filter = std::env::var("SS_FILTER").ok();
    if let Some(f) = &filter {
        files.retain(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(f.as_str()))
        });
    }
    let mut bus = Bus {
        mem: vec![0; 1 << 24],
        touched: Vec::new(),
        log: Vec::new(),
    };
    let (mut total, mut state_ok, mut cycles_ok) = (0usize, 0usize, 0usize);
    let mut cycle_diff_ops: Vec<String> = Vec::new();
    for path in files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Ok(file) = std::fs::File::open(&path) else {
            continue;
        };
        let mut text = String::new();
        if GzDecoder::new(file).read_to_string(&mut text).is_err() {
            eprintln!("{name}: unreadable");
            continue;
        }
        let Ok(Value::Array(cases)) = serde_json::from_str::<Value>(&text) else {
            eprintln!("{name}: bad JSON");
            continue;
        };
        let (mut s_ok, mut c_ok) = (0usize, 0usize);
        for case in &cases {
            let (init, fin) = (&case["initial"], &case["final"]);
            for a in bus.touched.drain(..) {
                bus.mem[a as usize] = 0;
            }
            bus.log.clear();
            let init_ram = ram_pairs(init);
            for (a, v) in &init_ram {
                bus.mem[*a as usize] = *v;
                bus.touched.push(*a);
            }
            let mut cpu = Cpu::new();
            cpu.set_regs(regs_of(init));
            let (start_pc, start_pb) = (cpu.regs().pc, cpu.regs().pb);
            cpu.step(&mut bus);
            // MVN/MVP tests run the whole block: repeat until PC moves past the opcode.
            let block = matches!(name.get(..2), Some("44" | "54"));
            while block && cpu.regs().pc == start_pc && cpu.regs().pb == start_pb {
                cpu.step(&mut bus);
            }
            let fin_ram = ram_pairs(fin);
            let ok = *cpu.regs() == regs_of(fin)
                && fin_ram.iter().all(|(a, v)| bus.mem[*a as usize] == *v);
            if !ok && filter.is_some() {
                println!(
                    "FAIL {}: got {:?} want {:?} init {:?}",
                    case["name"],
                    cpu.regs(),
                    regs_of(fin),
                    regs_of(init)
                );
            }
            if ok {
                s_ok += 1;
            }
            if bus.log == expected_cycles(case) {
                c_ok += 1;
            }
        }
        if s_ok != cases.len() {
            println!(
                "{name}: state {s_ok}/{} cycles {c_ok}/{}",
                cases.len(),
                cases.len()
            );
        }
        if c_ok != cases.len() {
            cycle_diff_ops.push(name);
        }
        total += cases.len();
        state_ok += s_ok;
        cycles_ok += c_ok;
    }
    println!("TOTAL: state {state_ok}/{total} cycles {cycles_ok}/{total}");
    println!("opcodes with cycle differences: {cycle_diff_ops:?}");
    assert_eq!(state_ok, total, "register/RAM mismatches");
}
