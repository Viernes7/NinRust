//! SingleStepTests runner for the 68000 (`cargo test --release --test m68k_sst -- --ignored --nocapture`).

use flate2::read::GzDecoder;
use ninrust_md::m68k::M68k;
use ninrust_md::m68k::test_bus::FlatBus;
use serde_json::Value;
use std::io::Read;
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test_roms/md/680x0")
}

fn num(v: &Value, key: &str) -> u32 {
    v[key].as_u64().unwrap_or(0) as u32
}

fn load(cpu: &mut M68k, bus: &mut FlatBus, st: &Value) {
    for i in 0..8 {
        cpu.set_d(i, num(st, &format!("d{i}")));
    }
    cpu.set_usp(num(st, "usp"));
    cpu.set_ssp(num(st, "ssp"));
    cpu.set_sr(num(st, "sr") as u16);
    for i in 0..7 {
        cpu.set_a(i, num(st, &format!("a{i}")));
    }
    let pc = num(st, "pc");
    cpu.set_pc(pc);
    if let Some(ram) = st["ram"].as_array() {
        for e in ram {
            bus.mem[(num(e, "0") as usize) & 0xFF_FFFF] = 0;
            let (a, v) = (
                e[0].as_u64().unwrap_or(0) as usize,
                e[1].as_u64().unwrap_or(0) as u8,
            );
            bus.mem[a & 0xFF_FFFF] = v;
        }
    }
    if let Some(pf) = st["prefetch"].as_array() {
        for (i, w) in pf.iter().enumerate() {
            bus.put16(pc + 2 * i as u32, w.as_u64().unwrap_or(0) as u16);
        }
    }
}

fn state_matches(cpu: &M68k, bus: &FlatBus, st: &Value) -> bool {
    let mut ok = (0..8).all(|i| cpu.d(i) == num(st, &format!("d{i}")));
    ok &= (0..7).all(|i| cpu.a(i) == num(st, &format!("a{i}")));
    ok &= cpu.usp() == num(st, "usp") && cpu.ssp() == num(st, "ssp");
    ok &= cpu.sr() == num(st, "sr") as u16 && cpu.pc() == num(st, "pc");
    if let Some(ram) = st["ram"].as_array() {
        for e in ram {
            let (a, v) = (
                e[0].as_u64().unwrap_or(0) as usize,
                e[1].as_u64().unwrap_or(0) as u8,
            );
            ok &= bus.mem[a & 0xFF_FFFF] == v;
        }
    }
    ok
}

#[test]
#[ignore]
fn single_step_tests() {
    let verbose = std::env::var("SST_VERBOSE").is_ok();
    let filter = std::env::var("SST_ONLY").ok();
    let Ok(rd) = std::fs::read_dir(dir()) else {
        println!("test_roms/md/680x0 not found; skipping");
        return;
    };
    let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    files.retain(|p| p.to_string_lossy().ends_with(".json.gz"));
    files.sort();
    let mut bus = FlatBus::new();
    let (mut worst_state, mut total_cases) = (100.0f64, 0usize);
    for path in files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if filter.as_ref().is_some_and(|f| !name.contains(f.as_str())) {
            continue;
        }
        let Ok(file) = std::fs::File::open(&path) else {
            continue;
        };
        let mut text = String::new();
        if GzDecoder::new(file).read_to_string(&mut text).is_err() {
            continue;
        }
        let Ok(Value::Array(cases)) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let (mut state_ok, mut cycles_ok, mut shown) = (0usize, 0usize, 0);
        for case in &cases {
            let mut cpu = M68k::new();
            let (init, fin) = (&case["initial"], &case["final"]);
            load(&mut cpu, &mut bus, init);
            let cycles = cpu.step(&mut bus);
            let sok = state_matches(&cpu, &bus, fin);
            let cok = u64::from(cycles) == case["length"].as_u64().unwrap_or(u64::MAX);
            state_ok += usize::from(sok);
            cycles_ok += usize::from(cok);
            if verbose && (!sok || !cok) && shown < 3 {
                shown += 1;
                println!(
                    "  FAIL {} cycles={cycles} want={} diff:{}",
                    case["name"],
                    case["length"],
                    diff(&cpu, &bus, fin)
                );
            }
            for st in [init, fin] {
                if let Some(ram) = st["ram"].as_array() {
                    for e in ram {
                        bus.mem[(e[0].as_u64().unwrap_or(0) as usize) & 0xFF_FFFF] = 0;
                    }
                }
            }
            let pc = num(init, "pc") as usize;
            for k in 0..4 {
                bus.mem[(pc + k) & 0xFF_FFFF] = 0;
            }
            for k in 0..64 {
                bus.mem[k] = 0;
            }
            let ssp = num(init, "ssp") as usize;
            for k in ssp.saturating_sub(16)..ssp + 16 {
                bus.mem[k & 0xFF_FFFF] = 0;
            }
        }
        let n = cases.len().max(1);
        let sp = 100.0 * state_ok as f64 / n as f64;
        worst_state = worst_state.min(sp);
        total_cases += cases.len();
        println!(
            "{name:<18} state {sp:6.2}%  cycles {:6.2}%  ({} cases)",
            100.0 * cycles_ok as f64 / n as f64,
            cases.len()
        );
    }
    println!("cases: {total_cases}, worst state: {worst_state:.2}%");
}

fn diff(cpu: &M68k, bus: &FlatBus, st: &Value) -> String {
    let mut out = String::new();
    for i in 0..8 {
        if cpu.d(i) != num(st, &format!("d{i}")) {
            out += &format!(" d{i}={:x}/{:x}", cpu.d(i), num(st, &format!("d{i}")));
        }
    }
    for i in 0..7 {
        if cpu.a(i) != num(st, &format!("a{i}")) {
            out += &format!(" a{i}={:x}/{:x}", cpu.a(i), num(st, &format!("a{i}")));
        }
    }
    for (n, g, w) in [
        ("usp", cpu.usp(), num(st, "usp")),
        ("ssp", cpu.ssp(), num(st, "ssp")),
        ("sr", u32::from(cpu.sr()), num(st, "sr")),
        ("pc", cpu.pc(), num(st, "pc")),
    ] {
        if g != w {
            out += &format!(" {n}={g:x}/{w:x}");
        }
    }
    if let Some(ram) = st["ram"].as_array() {
        for e in ram {
            let (a, v) = (
                e[0].as_u64().unwrap_or(0) as usize,
                e[1].as_u64().unwrap_or(0) as u8,
            );
            if bus.mem[a & 0xFF_FFFF] != v {
                out += &format!(" [{a:x}]={:x}/{v:x}", bus.mem[a & 0xFF_FFFF]);
            }
        }
    }
    out
}

#[test]
#[ignore]
fn dump_case() {
    let (Ok(file), Ok(name)) = (std::env::var("SST_FILE"), std::env::var("SST_CASE")) else {
        return;
    };
    let mut text = String::new();
    let f = std::fs::File::open(dir().join(file)).expect("open");
    GzDecoder::new(f).read_to_string(&mut text).expect("read");
    let v: Value = serde_json::from_str(&text).expect("json");
    for c in v.as_array().expect("array") {
        if c["name"].as_str() == Some(name.as_str()) {
            println!(
                "{}
 init sr={} pc={} op={} d0={} d1={} d3={} a0={} ssp={} prefetch={}
 final sr={} pc={}
 tx={}",
                c["name"],
                c["initial"]["sr"],
                c["initial"]["pc"],
                c["initial"]["prefetch"],
                c["initial"]["d0"],
                c["initial"]["d1"],
                c["initial"]["d3"],
                c["initial"]["a0"],
                c["initial"]["ssp"],
                c["initial"]["prefetch"],
                c["final"]["sr"],
                c["final"]["pc"],
                c["transactions"]
            );
        }
    }
}

#[test]
#[ignore]
fn div_stats() {
    let Ok(file) = std::env::var("SST_FILE") else {
        return;
    };
    let mut text = String::new();
    let f = std::fs::File::open(dir().join(file)).expect("open");
    GzDecoder::new(f).read_to_string(&mut text).expect("read");
    let v: Value = serde_json::from_str(&text).expect("json");
    let mut n = 0;
    for c in v.as_array().expect("array") {
        let op = c["initial"]["prefetch"][0].as_u64().unwrap_or(0) as u32;
        if (op >> 3) & 7 != 0 || n > 40 {
            continue;
        }
        let (dn, r) = ((op >> 9) & 7, op & 7);
        let dividend = num(&c["initial"], &format!("d{dn}"));
        let divisor = num(&c["initial"], &format!("d{r}")) & 0xFFFF;
        let sr = num(&c["final"], "sr");
        if sr & 2 != 0 {
            n += 1;
            println!(
                "dividend={dividend:08x} divisor={divisor:04x} initsr={:x} sr={sr:x} len={}",
                num(&c["initial"], "sr"),
                c["length"]
            );
        }
    }
}
