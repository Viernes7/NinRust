//! SingleStepTests SPC700 runner (ignored by default; needs `test_roms/snes/spc700/*.json`).
//!
//! Compares registers, RAM, cycle count and the sequence of write cycles. Idle cycles are
//! not compared by address (the reference logs them as bus reads).

use ninrust_snes::smp::{Regs, Smp, SmpBus};
use serde_json::Value;
use std::path::PathBuf;

struct Bus {
    ram: Vec<u8>,
    writes: Vec<(u16, u8)>,
}

impl SmpBus for Bus {
    fn read(&mut self, a: u16) -> u8 {
        self.ram[a as usize]
    }
    fn write(&mut self, a: u16, v: u8) {
        self.ram[a as usize] = v;
        self.writes.push((a, v));
    }
    fn idle(&mut self) {}
}

fn field(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap_or(0)
}

fn regs_of(v: &Value) -> Regs {
    Regs {
        a: field(v, "a") as u8,
        x: field(v, "x") as u8,
        y: field(v, "y") as u8,
        sp: field(v, "sp") as u8,
        pc: field(v, "pc") as u16,
        psw: field(v, "psw") as u8,
    }
}

fn run_case(case: &Value) -> bool {
    let mut bus = Bus {
        ram: vec![0; 0x10000],
        writes: vec![],
    };
    for e in case["initial"]["ram"].as_array().into_iter().flatten() {
        bus.ram[e[0].as_u64().unwrap_or(0) as usize & 0xFFFF] = e[1].as_u64().unwrap_or(0) as u8;
    }
    let mut smp = Smp::new();
    smp.set_regs(regs_of(&case["initial"]));
    let cycles = smp.step(&mut bus);
    let exp: &[Value] = case["cycles"].as_array().map_or(&[], |a| a.as_slice());
    let exp_writes: Vec<(u16, u8)> = exp
        .iter()
        .filter(|c| c[2].as_str() == Some("write"))
        .map(|c| {
            (
                c[0].as_u64().unwrap_or(0) as u16,
                c[1].as_u64().unwrap_or(0) as u8,
            )
        })
        .collect();
    let ram_ok = case["final"]["ram"]
        .as_array()
        .into_iter()
        .flatten()
        .all(|e| {
            bus.ram[e[0].as_u64().unwrap_or(0) as usize & 0xFFFF]
                == e[1].as_u64().unwrap_or(0) as u8
        });
    *smp.regs() == regs_of(&case["final"])
        && ram_ok
        && cycles as usize == exp.len()
        && bus.writes == exp_writes
}

#[test]
#[ignore]
fn single_step_spc700() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test_roms/snes/spc700");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        eprintln!("no spc700 test data at {dir:?}; skipping");
        return;
    };
    let mut files: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    let (mut total, mut passed) = (0usize, 0usize);
    for f in &files {
        let Ok(text) = std::fs::read_to_string(f) else {
            continue;
        };
        let Ok(Value::Array(cases)) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let ok = cases.iter().filter(|c| run_case(c)).count();
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        println!("{name}: {ok}/{}", cases.len());
        total += cases.len();
        passed += ok;
    }
    println!("TOTAL {passed}/{total}");
    assert_eq!(passed, total);
}
