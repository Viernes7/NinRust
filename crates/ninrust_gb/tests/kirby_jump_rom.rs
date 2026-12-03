//! Kirby Tilt 'n' Tumble: the Z "tilt jump" pulse makes Kirby jump after the
//! user's tutorial replay. Run with `-- --ignored --nocapture`.

use ninrust_core::{Button, InputState, Replay, System};
use ninrust_gb::GameBoy;

const ROM: &str = r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\Games_gbc\Kirby Tilt 'n' Tumble (USA).gbc";
const REPLAY: &str =
    r"C:\Users\Usuario\AppData\Roaming\NinRust\replays\Kirby Tilt 'n' Tumble (USA)-1796190855.rpl";
/// Frames after the replay before Z is pressed.
const SETTLE: usize = 20;
/// Frames observed after the replay.
const WINDOW: usize = 90;

/// Machine at the end of the replay, or `None` when the files are missing.
fn after_replay() -> Option<GameBoy> {
    let rom = std::fs::read(ROM).ok()?;
    let data = std::fs::read(REPLAY).ok()?;
    let replay = Replay::decode(&data).ok()?;
    let mut gb = GameBoy::new_with_rom_bytes("kirby.gbc", &rom).ok()?;
    gb.load_state(replay.start_state()).ok()?;
    for i in 0..replay.len() {
        gb.run_frame(&replay.frame(i)?);
    }
    Some(gb)
}

/// Runs the window and returns each frame's RGBA pixels.
fn window(mut gb: GameBoy, z_at: Option<usize>) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    for f in 0..WINDOW {
        let mut input = InputState::new();
        if z_at == Some(f) {
            input.press(0, Button::Z);
        }
        gb.run_frame(&input);
        frames.push(gb.frame().pixels().to_vec());
    }
    frames
}

/// Centroid (x, y) of the pixels of `color` in the play area, if any.
fn centroid(frame: &[u8], color: [u8; 4]) -> Option<(i32, i32)> {
    let (mut n, mut sx, mut sy) = (0i32, 0i32, 0i32);
    for (i, p) in frame.chunks_exact(4).enumerate() {
        let (x, y) = ((i % 160) as i32, (i / 160) as i32);
        if p == color && y < 134 && (20..110).contains(&x) {
            n += 1;
            sx += x;
            sy += y;
        }
    }
    (n >= 20).then(|| (sx / n, sy / n))
}

/// Highest rise (pixels) and widest sideways shift of Kirby during the window.
fn track(frames: &[Vec<u8>], kirby: [u8; 4], start: (i32, i32)) -> (i32, i32) {
    let (mut rise, mut dx) = (0, 0);
    for frame in frames {
        if let Some((x, y)) = centroid(frame, kirby) {
            rise = rise.max(start.1 - y);
            dx = dx.max((x - start.0).abs());
        }
    }
    (rise, dx)
}

#[test]
#[ignore]
fn kirby_jumps_with_z_and_not_without() {
    let Some(gb) = after_replay() else {
        println!("Skipping: ROM or replay not found");
        return;
    };
    let state = gb.save_state();
    let Ok(rom) = std::fs::read(ROM) else {
        return;
    };
    let fresh = || {
        let mut g = GameBoy::new_with_rom_bytes("kirby.gbc", &rom).expect("valid cartridge");
        g.load_state(&state).expect("state loads");
        g
    };
    let base = window(fresh(), None);
    // Kirby's body colour, sampled where he stands after the replay.
    let off = (93 * 160 + 62) * 4;
    let kirby = [
        base[0][off],
        base[0][off + 1],
        base[0][off + 2],
        base[0][off + 3],
    ];
    let start = centroid(&base[0], kirby).expect("Kirby is on screen");
    let (rise, dx) = track(&base, kirby, start);
    println!("without Z: rise={rise} dx={dx}");
    assert!(rise < 5, "Kirby moved without Z");
    for z_at in [2, 10, SETTLE, 33, 47] {
        let (rise, dx) = track(&window(fresh(), Some(z_at)), kirby, start);
        println!("Z at frame {z_at}: rise={rise} dx={dx}");
        assert!(rise >= 30, "Kirby did not jump (Z at {z_at}): rise={rise}");
        assert!(dx <= 6, "Kirby drifted sideways (Z at {z_at}): dx={dx}");
    }
}
