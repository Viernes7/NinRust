//! Tests of the arithmetic SWIs.

use super::tests_data::Mock;
use super::tests_data::run;
use super::*;

fn regs(n: u8, r: [u32; 4]) -> (u32, u32, u32) {
    let (c, _) = run(n, &mut Mock::default(), r);
    (c.reg(0), c.reg(1), c.reg(3))
}

#[test]
fn div_vectors() {
    assert_eq!(regs(6, [7, 2, 0, 0]), (3, 1, 3));
    assert_eq!(
        regs(6, [(-7i32) as u32, 2, 0, 0]),
        ((-3i32) as u32, (-1i32) as u32, 3)
    );
    assert_eq!(regs(6, [7, (-2i32) as u32, 0, 0]), ((-3i32) as u32, 1, 3));
    assert_eq!(regs(7, [2, 7, 0, 0]), (3, 1, 3));
    assert_eq!(regs(6, [5, 0, 0, 0]), (1, 5, 1));
    assert_eq!(
        regs(6, [(-5i32) as u32, 0, 0, 0]),
        (u32::MAX, (-5i32) as u32, 1)
    );
    assert_eq!(regs(6, [0x8000_0000, u32::MAX, 0, 0]).0, 0x8000_0000);
}

#[test]
fn sqrt_vectors() {
    for (i, o) in [
        (0, 0),
        (1, 1),
        (2, 1),
        (4, 2),
        (99, 9),
        (0xFFFF_FFFF, 0xFFFF),
    ] {
        assert_eq!(regs(8, [i, 0, 0, 0]).0, o);
    }
}

#[test]
fn arctan_vectors() {
    assert_eq!(regs(9, [0, 0, 0, 0]).0, 0);
    let a = regs(0x0A, [1, 1, 0, 0]).0;
    assert!((0x1FFE..=0x2000).contains(&a), "{a:#x}");
    assert_eq!(regs(0x0A, [0, 1, 0, 0]).0, 0x4000);
    assert_eq!(regs(0x0A, [(-1i32) as u32, 0, 0, 0]).0, 0x8000);
    assert_eq!(regs(0x0A, [0, (-1i32) as u32, 0, 0]).0, 0xC000);
    let b = regs(0x0A, [1, (-1i32) as u32, 0, 0]).0;
    assert!((0xDFFE..=0xE000).contains(&b), "{b:#x}");
}

#[test]
fn outcomes() {
    let mut m = Mock::default();
    assert_eq!(run(2, &mut m, [0; 4]).1, SwiOutcome::Halt);
    assert_eq!(run(3, &mut m, [0; 4]).1, SwiOutcome::Stop);
    assert_eq!(run(4, &mut m, [0; 4]).1, SwiOutcome::NeedsStub);
    assert_eq!(run(0, &mut m, [0; 4]).1, SwiOutcome::SoftReset);
}
