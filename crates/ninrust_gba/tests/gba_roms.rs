//! Runs jsmolka's GBA test ROMs through the whole system (`cargo test -- --ignored`).

use ninrust_core::{InputState, System};
use ninrust_gba::Gba;

fn run_rom(name: &str) {
    let path = format!(
        "{}/../../test_roms/gba/{name}.gba",
        env!("CARGO_MANIFEST_DIR")
    );
    let Ok(bytes) = std::fs::read(&path) else {
        println!("{name}.gba not found at {path}; skipping");
        return;
    };
    let mut gba = Gba::from_bytes(&bytes).expect("valid ROM");
    let input = InputState::new();
    let mut last_pc = u32::MAX;
    let mut frames = 0;
    for f in 0..600 {
        gba.run_frame(&input);
        frames = f + 1;
        let pc = gba.cpu().pc();
        if pc == last_pc {
            break;
        }
        last_pc = pc;
    }
    println!(
        "{name}: frames {frames}, pc {:#010x}, r12 = {}",
        gba.cpu().pc(),
        gba.cpu().reg(12)
    );
    assert_eq!(gba.cpu().reg(12), 0, "{name}: first failed test number");
}

macro_rules! rom_test {
    ($($name:ident),*) => {$(
        #[test]
        #[ignore]
        fn $name() {
            run_rom(stringify!($name));
        }
    )*};
}

rom_test!(arm, thumb, memory, bios, sram, flash64, flash128, none, nes);
