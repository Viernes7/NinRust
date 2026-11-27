//! Save-state round trip.

use super::Ppu;
use super::test_bus::{TestBus, run_dots};
use ninrust_core::state_format::{StateReader, StateWriter};

fn busy_scene() -> (Ppu, TestBus) {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    for (i, b) in bus.mem.iter_mut().enumerate() {
        *b = (i.wrapping_mul(31) ^ (i >> 3)) as u8;
    }
    for (i, b) in ppu.oam.iter_mut().enumerate() {
        *b = (i * 7) as u8;
    }
    ppu.palette = core::array::from_fn(|i| (i * 3) as u8 & 0x3F);
    ppu.cpu_write(0x2000, 0x88, &mut bus);
    ppu.cpu_write(0x2005, 0x13, &mut bus);
    ppu.cpu_write(0x2005, 0x2A, &mut bus);
    ppu.cpu_write(0x2001, 0x1E, &mut bus);
    (ppu, bus)
}

fn snapshot(ppu: &Ppu) -> Vec<u8> {
    let mut w = StateWriter::new();
    ppu.save_state(&mut w);
    w.into_bytes()
}

#[test]
fn save_and_load_continue_identically() {
    let (mut ppu, mut bus) = busy_scene();
    run_dots(&mut ppu, &mut bus, 120_000);
    let saved = snapshot(&ppu);
    let mut bus_b = bus.clone();

    let mut restored = Ppu::new();
    let mut reader = StateReader::new(&saved);
    assert!(restored.load_state(&mut reader).is_ok());
    assert!(reader.is_finished());

    run_dots(&mut ppu, &mut bus, 100_000);
    run_dots(&mut restored, &mut bus_b, 100_000);
    assert_eq!(ppu.frame().crc32(), restored.frame().crc32());
    assert_eq!(snapshot(&ppu), snapshot(&restored));
    assert_eq!(ppu.frame_count(), restored.frame_count());
}

#[test]
fn truncated_state_is_an_error() {
    let (ppu, _) = busy_scene();
    let saved = snapshot(&ppu);
    let mut other = Ppu::new();
    let mut reader = StateReader::new(&saved[..saved.len() / 2]);
    assert!(other.load_state(&mut reader).is_err());
}

#[test]
fn skip_armed_round_trips() {
    for armed in [false, true] {
        let (mut ppu, _) = busy_scene();
        ppu.skip_armed = armed;
        let saved = snapshot(&ppu);
        let mut restored = Ppu::new();
        restored.skip_armed = !armed;
        let mut reader = StateReader::new(&saved);
        assert!(restored.load_state(&mut reader).is_ok());
        assert_eq!(restored.skip_armed, armed);
        assert_eq!(snapshot(&restored), saved);
    }
}
