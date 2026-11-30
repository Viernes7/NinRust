//! Lethal Enforcers II with a synthetic light gun replay (ignored by default;
//! skipped when the ROM is absent).

use ninrust_core::{InputState, PointerState, System};
use ninrust_md::md::MegaDrive;

const ROM: &str = r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\sega (genesis.gen)\Lethal Enforcers II - Gun Fighters (Europe).gen";

#[test]
#[ignore]
fn lethal_enforcers_ii_reaches_gameplay_with_gun() {
    let Ok(bytes) = std::fs::read(ROM) else {
        eprintln!("ROM missing, skipped");
        return;
    };
    let mut md = MegaDrive::from_bytes(&bytes).expect("rom loads");
    assert!(md.bus().io.justifier().is_some(), "gun not detected");
    let mut audio = Vec::new();
    let mut last_hv = None;
    let mut ext_irqs = 0u32;
    let mut crcs = std::collections::BTreeSet::new();
    for f in 0..1800u32 {
        let mut input = InputState::new();
        input.set_pointer(PointerState {
            x: 160,
            y: 112,
            on_screen: true,
            trigger: f % 30 < 3,
            start: (10..14).contains(&(f % 90)),
        });
        md.run_frame(&input);
        audio.clear();
        md.drain_audio(&mut audio);
        let hv = md.bus().vdp.latched_hv();
        if hv.is_some() && hv != last_hv {
            println!("frame {f}: latched HV {:#06x}", hv.unwrap_or(0));
        }
        if hv.is_some() {
            ext_irqs += 1;
        }
        last_hv = hv;
        crcs.insert(md.frame().crc32());
        if f % 100 == 99 {
            let lit = md
                .frame()
                .pixels()
                .chunks(4)
                .filter(|p| p[0] | p[1] | p[2] != 0)
                .count();
            println!(
                "frame {f}: crc {:08x} lit {lit} pc {:#x} ctrl2 {:#04x}",
                md.frame().crc32(),
                md.m68k().pc(),
                md.bus_mut().io.read(0x0B)
            );
        }
    }
    println!(
        "frames with a latch: {ext_irqs}, distinct frames: {}",
        crcs.len()
    );
    // Attract mode alone repeats a short loop; gameplay (menu, stage, aim
    // test) produces a long stream of different pictures.
    assert!(ext_irqs > 0, "the HV latch never fired");
    assert!(crcs.len() > 300, "the game looks stuck");
}
