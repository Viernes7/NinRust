//! Decode table sanity checks.

use super::decode::{Access, Mode, Op, decode};

#[test]
fn decode_covers_key_opcodes() {
    assert_eq!(decode(0xA9), (Op::Lda, Mode::Imm));
    assert_eq!(decode(0x91), (Op::Sta, Mode::Izy));
    assert_eq!(decode(0xB6), (Op::Ldx, Mode::Zpy));
    assert_eq!(decode(0xBE), (Op::Ldx, Mode::Aby));
    assert_eq!(decode(0xEB), (Op::Sbc, Mode::Imm));
    assert_eq!(decode(0x0A), (Op::Asl, Mode::Acc));
    assert_eq!(decode(0xDF), (Op::Dcp, Mode::Abx));
    assert_eq!(decode(0x6C), (Op::JmpInd, Mode::Imp));
    assert_eq!(Op::Isc.access(), Access::Rmw);
    assert_eq!(Op::Sax.access(), Access::Write);
}

#[test]
fn every_opcode_executes_without_panicking() {
    use super::test_bus::setup;
    for opcode in 0..=255u8 {
        let (mut cpu, mut bus) = setup(&[opcode, 0x10, 0x20]);
        cpu.step(&mut bus);
        assert!(cpu.cycles() >= 1, "opcode {opcode:02X}");
    }
}
