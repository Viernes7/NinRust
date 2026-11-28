//! Runs jsmolka's `thumb.gba` test ROM on the Thumb core with a minimal bus.

use ninrust_gba::cpu::{Access, Cpu, CpuBus};

struct RomBus {
    rom: Vec<u8>,
    ewram: Vec<u8>,
    iwram: Vec<u8>,
}

impl RomBus {
    fn read(&self, addr: u32, len: usize) -> u32 {
        let (mem, off): (&[u8], usize) = match addr >> 24 {
            0x08..=0x09 => (&self.rom, (addr & 0x01FF_FFFF) as usize),
            0x02 => (&self.ewram, (addr & 0x3_FFFF) as usize),
            0x03 => (&self.iwram, (addr & 0x7FFF) as usize),
            _ => return 0,
        };
        (0..len).fold(0, |a, k| {
            a | u32::from(*mem.get(off + k).unwrap_or(&0)) << (8 * k)
        })
    }

    fn write(&mut self, addr: u32, v: u32, len: usize) {
        let addr = addr & !(len as u32 - 1); // the CPU passes unaligned store addresses
        let (mem, off) = match addr >> 24 {
            0x02 => (&mut self.ewram, (addr & 0x3_FFFF) as usize),
            0x03 => (&mut self.iwram, (addr & 0x7FFF) as usize),
            _ => return,
        };
        for k in 0..len {
            if let Some(b) = mem.get_mut(off + k) {
                *b = (v >> (8 * k)) as u8;
            }
        }
    }
}

impl CpuBus for RomBus {
    fn read8(&mut self, a: u32, _: Access) -> u8 {
        self.read(a, 1) as u8
    }
    fn read16(&mut self, a: u32, _: Access) -> u16 {
        self.read(a, 2) as u16
    }
    fn read32(&mut self, a: u32, _: Access) -> u32 {
        self.read(a, 4)
    }
    fn write8(&mut self, a: u32, v: u8, _: Access) {
        self.write(a, u32::from(v), 1);
    }
    fn write16(&mut self, a: u32, v: u16, _: Access) {
        self.write(a, u32::from(v), 2);
    }
    fn write32(&mut self, a: u32, v: u32, _: Access) {
        self.write(a, v, 4);
    }
    fn idle(&mut self, _: u32) {}
    fn irq_pending(&self) -> bool {
        false
    }
}

#[test]
#[ignore]
fn thumb_gba_passes() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test_roms/gba/thumb.gba");
    let Ok(rom) = std::fs::read(path) else {
        println!("thumb.gba not found at {path}; skipping");
        return;
    };
    let mut bus = RomBus {
        rom,
        ewram: vec![0; 0x4_0000],
        iwram: vec![0; 0x8000],
    };
    let mut cpu = Cpu::new();
    cpu.boot_to_rom(0x0800_0000);
    let mut last = u32::MAX;
    for _ in 0..50_000_000u64 {
        cpu.step(&mut bus);
        let pc = cpu.executing_pc();
        if pc == last {
            break;
        }
        last = pc;
    }
    println!(
        "final pc {:#x}, thumb {}, r12 = {}",
        cpu.executing_pc(),
        cpu.in_thumb(),
        cpu.reg(12)
    );
    assert_eq!(cpu.reg(12), 0, "first failed test number");
}
