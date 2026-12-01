use super::*;
use crate::smp::bus::SmpBus;

fn boot() -> Apu {
    let mut apu = Apu::new();
    apu.run(5_000);
    apu
}

/// Uploads `prog` to `addr` through the IPL protocol and jumps to it.
fn upload(apu: &mut Apu, addr: u16, prog: &[u8]) {
    apu.cpu_write(2, addr as u8);
    apu.cpu_write(3, (addr >> 8) as u8);
    apu.cpu_write(1, 1);
    apu.cpu_write(0, 0xCC);
    apu.run(2_000);
    assert_eq!(apu.cpu_read(0), 0xCC);
    for (i, b) in prog.iter().enumerate() {
        apu.cpu_write(1, *b);
        apu.cpu_write(0, i as u8);
        apu.run(2_000);
        assert_eq!(apu.cpu_read(0), i as u8);
    }
    apu.cpu_write(2, addr as u8);
    apu.cpu_write(3, (addr >> 8) as u8);
    apu.cpu_write(1, 0);
    apu.cpu_write(0, (prog.len() as u8).wrapping_add(2));
    apu.run(2_000);
}

#[test]
fn boot_signature() {
    let mut apu = boot();
    assert_eq!(apu.cpu_read(0), 0xAA);
    assert_eq!(apu.cpu_read(1), 0xBB);
}

#[test]
fn uploaded_program_writes_port() {
    let mut apu = boot();
    // MOV A,#$5A ; MOV $F4,A ; BRA -2
    upload(&mut apu, 0x0200, &[0xE8, 0x5A, 0xC4, 0xF4, 0x2F, 0xFE]);
    apu.run(1_000);
    assert_eq!(apu.cpu_read(0), 0x5A);
}

#[test]
fn timer0_counts() {
    let mut apu = boot();
    apu.bus.write(0xFA, 1);
    apu.bus.write(0xF1, 0x81);
    apu.bus.advance(1024);
    assert_eq!(apu.bus.read(0xFD), 8);
    assert_eq!(apu.bus.read(0xFD), 0);
}

#[test]
fn control_bit7_selects_ipl_or_ram() {
    let mut apu = boot();
    assert_eq!(apu.bus.read(0xFFC0), crate::smp::ipl::IPL_ROM[0]);
    apu.bus.write(0xFFC0, 0x77);
    apu.bus.write(0xF1, 0x00);
    assert_eq!(apu.bus.read(0xFFC0), 0x77);
}

#[test]
fn audio_rate() {
    let mut apu = boot();
    let mut out = Vec::new();
    apu.drain_audio(&mut out);
    out.clear();
    apu.run(1_024_000);
    apu.drain_audio(&mut out);
    let frames = out.len() / 2;
    assert!((47_998..=48_002).contains(&frames), "{frames}");
}

#[test]
fn state_round_trip() {
    let mut a = boot();
    upload(&mut a, 0x0200, &[0xE8, 0x5A, 0xC4, 0xF4, 0x2F, 0xFE]);
    a.run(777);
    a.drain_audio(&mut Vec::new());
    let mut w = StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = Apu::new();
    b.load_state(&mut StateReader::new(&bytes)).unwrap();
    a.run(50_000);
    b.run(50_000);
    let (mut oa, mut ob) = (Vec::new(), Vec::new());
    a.drain_audio(&mut oa);
    b.drain_audio(&mut ob);
    assert_eq!(a.cpu_read(0), b.cpu_read(0));
    assert_eq!(a.smp.regs(), b.smp.regs());
    assert_eq!(oa.len(), ob.len());
    assert_eq!(oa[oa.len() - 100..], ob[ob.len() - 100..]);
}
