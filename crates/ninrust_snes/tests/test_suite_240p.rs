//! Boots the 240p Test Suite when present (ignored by default).

use ninrust_core::{InputState, System};
use ninrust_snes::snes::Snes;

#[test]
#[ignore]
fn test_suite_240p_boots() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test_roms/snes");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let n = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        if n.contains("240p") && (n.ends_with(".sfc") || n.ends_with(".smc")) {
            let bytes = std::fs::read(&p).expect("read");
            let mut s = Snes::from_bytes(&bytes).expect("load");
            for _ in 0..300 {
                s.run_frame(&InputState::new());
            }
            println!("240p crc {:08x}", s.frame().crc32());
            return;
        }
    }
}
