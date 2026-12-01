//! IPL protocol test with a simulated host CPU.

use super::ipl::{IPL_BASE, IPL_ROM};
use super::{Smp, SmpBus};

struct Bus {
    ram: Vec<u8>,
    host_out: [u8; 4],
    smp_out: [u8; 4],
}

impl SmpBus for Bus {
    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0xF4..=0xF7 => self.host_out[(addr - 0xF4) as usize],
            0xFFC0..=0xFFFF => IPL_ROM[(addr - IPL_BASE) as usize],
            _ => self.ram[addr as usize],
        }
    }
    fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0xF4..=0xF7 => self.smp_out[(addr - 0xF4) as usize] = v,
            _ => self.ram[addr as usize] = v,
        }
    }
    fn idle(&mut self) {}
}

fn run_until(smp: &mut Smp, bus: &mut Bus, f: impl Fn(&Bus) -> bool) {
    for _ in 0..100_000 {
        if f(bus) {
            return;
        }
        smp.step(bus);
    }
    panic!("timeout");
}

#[test]
fn ipl_uploads_and_runs_program() {
    let mut bus = Bus {
        ram: vec![0xFF; 0x10000],
        host_out: [0; 4],
        smp_out: [0; 4],
    };
    let mut smp = Smp::new();
    smp.reset(&mut bus);
    assert_eq!(smp.regs().pc, IPL_BASE);
    run_until(&mut smp, &mut bus, |b| {
        b.smp_out[0] == 0xAA && b.smp_out[1] == 0xBB
    });
    assert_eq!(bus.ram[0x10], 0, "zero page cleared");

    // Program: MOV A,#$5A ; MOV $F4,A ; BRA -2, padded to 16 bytes.
    let mut prog = vec![0xE8, 0x5A, 0xC4, 0xF4, 0x2F, 0xFE];
    prog.resize(16, 0x00);
    bus.host_out[2] = 0x00;
    bus.host_out[3] = 0x02;
    bus.host_out[1] = 1;
    bus.host_out[0] = 0xCC;
    run_until(&mut smp, &mut bus, |b| b.smp_out[0] == 0xCC);
    for (i, &byte) in prog.iter().enumerate() {
        bus.host_out[1] = byte;
        bus.host_out[0] = i as u8;
        run_until(&mut smp, &mut bus, |b| b.smp_out[0] == i as u8);
    }
    assert_eq!(&bus.ram[0x200..0x210], &prog[..]);
    bus.host_out[2] = 0x00;
    bus.host_out[3] = 0x02;
    bus.host_out[1] = 0;
    bus.host_out[0] = 0x12;
    run_until(&mut smp, &mut bus, |b| b.smp_out[0] == 0x5A);
    assert!((0x200..0x210).contains(&smp.regs().pc));
}

/// One host-side port update: ports 2/3 (address), port 1 (data/mode), then port 0.
#[derive(Clone, Copy)]
struct Msg {
    addr: u16,
    p1: u8,
    p0: u8,
}

/// A host that, like a real game, reacts the instant it sees the echo on port 0.
fn run_script(smp: &mut Smp, bus: &mut Bus, script: &[Msg], last_is_jump: bool) {
    let mut next = 0;
    let mut expect: Option<u8> = None;
    for _ in 0..2_000_000 {
        if next < script.len() && expect.is_none() {
            let m = script[next];
            bus.host_out[2] = m.addr as u8;
            bus.host_out[3] = (m.addr >> 8) as u8;
            bus.host_out[1] = m.p1;
            bus.host_out[0] = m.p0;
            expect = Some(m.p0);
            next += 1;
        }
        smp.step(bus);
        if expect == Some(bus.smp_out[0]) {
            // Immediate reaction: the next message lands before the SMP's next step.
            expect = None;
            if next == script.len() {
                return;
            }
        }
        if last_is_jump && next == script.len() && smp.regs().pc < 0xFFC0 {
            return;
        }
    }
    panic!("IPL stalled at message {next}");
}

/// Regression: the command echo must come after the SMP has read the destination and
/// mode, so a host that starts the next block at once (F-ZERO, Zelda) cannot corrupt it.
#[test]
fn ipl_handles_back_to_back_blocks_with_zero_first_byte() {
    let mut bus = Bus {
        ram: vec![0xFF; 0x10000],
        host_out: [0; 4],
        smp_out: [0; 4],
    };
    let mut smp = Smp::new();
    smp.reset(&mut bus);
    run_until(&mut smp, &mut bus, |b| {
        b.smp_out[0] == 0xAA && b.smp_out[1] == 0xBB
    });
    let block1: Vec<u8> = (0..300u32).map(|i| (i * 7 + 1) as u8).collect();
    // Block 2 starts with a zero byte (index 0, data 0) and ends with an endless loop.
    let block2 = [0x00, 0xE8, 0x5A, 0xC4, 0xF4, 0x2F, 0xFE];
    let mut script = vec![Msg {
        addr: 0x0400,
        p1: 1,
        p0: 0xCC,
    }];
    for (i, &b) in block1.iter().enumerate() {
        script.push(Msg {
            addr: 0,
            p1: b,
            p0: i as u8,
        });
    }
    // New block: command value = last index + 2 (never equal to the expected index).
    script.push(Msg {
        addr: 0x0800,
        p1: 1,
        p0: (block1.len() as u8).wrapping_add(1),
    });
    for (i, &b) in block2.iter().enumerate() {
        script.push(Msg {
            addr: 0,
            p1: b,
            p0: i as u8,
        });
    }
    script.push(Msg {
        addr: 0x0800,
        p1: 0,
        p0: (block2.len() as u8).wrapping_add(2),
    });
    run_script(&mut smp, &mut bus, &script, true);
    assert_eq!(&bus.ram[0x400..0x400 + 300], &block1[..]);
    assert_eq!(&bus.ram[0x800..0x807], &block2[..]);
    run_until(&mut smp, &mut bus, |b| b.smp_out[0] == 0x5A);
}

/// Regression (Super Metroid): values other than `$CC` written to port 0 before the first
/// command (the game clears the ports with `$FF`) must not start a command, or the IPL jumps
/// to an unset address and never answers the real handshake.
#[test]
fn ipl_ignores_non_cc_before_first_command() {
    let mut bus = Bus {
        ram: vec![0xFF; 0x10000],
        host_out: [0; 4],
        smp_out: [0; 4],
    };
    let mut smp = Smp::new();
    smp.reset(&mut bus);
    run_until(&mut smp, &mut bus, |b| {
        b.smp_out[0] == 0xAA && b.smp_out[1] == 0xBB
    });
    for junk in [0xFF, 0x01, 0x80] {
        bus.host_out[0] = junk;
        for _ in 0..2_000 {
            smp.step(&mut bus);
        }
        assert!(
            smp.regs().pc >= IPL_BASE,
            "IPL left its boot ROM on {junk:#04x}"
        );
        assert_eq!(bus.smp_out[0], 0xAA, "no echo for {junk:#04x}");
    }
    let script = [
        Msg {
            addr: 0x0400,
            p1: 1,
            p0: 0xCC,
        },
        Msg {
            addr: 0,
            p1: 0x77,
            p0: 0,
        },
    ];
    run_script(&mut smp, &mut bus, &script, false);
    assert_eq!(bus.ram[0x400], 0x77);
}
