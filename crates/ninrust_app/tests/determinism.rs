//! Determinism checks: two cores fed the same inputs must match on every frame
//! (video, audio and save state), and a core restored from a mid-run save state
//! must keep matching (this is what a lockstep guest does when it joins).

use std::path::{Path, PathBuf};

use ninrust_app::emu::factory::create_system;
use ninrust_app::rom::load_rom;
use ninrust_core::crc32::crc32;
use ninrust_core::{InputState, System};

const USER_BIN: &str =
    r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin";

/// Tiny linear congruential generator (fixed seed, no external randomness).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 32) as u32
    }
}

/// Pseudo-random input script: every player's mask changes every few frames.
struct Script {
    lcg: Lcg,
    valid: u16,
    players: usize,
    input: InputState,
}

impl Script {
    fn new(sys: &dyn System) -> Self {
        let info = sys.info();
        let valid = info.buttons.iter().fold(0u16, |m, b| m | b.bit());
        Self {
            lcg: Lcg(0x5EED_1234_ABCD_0001),
            valid,
            players: usize::from(info.max_players),
            input: InputState::new(),
        }
    }

    fn next_frame(&mut self, frame: u32) -> InputState {
        if frame % 5 == 0 {
            for p in 0..self.players {
                let r = self.lcg.next();
                // One frame in four releases everything; otherwise random buttons.
                let mask = if r % 4 == 0 {
                    0
                } else {
                    (r >> 8) as u16 & self.valid
                };
                self.input.set_mask(p, mask);
            }
        }
        self.input
    }
}

/// Everything observable about one frame.
#[derive(Debug, PartialEq, Eq)]
struct Digest {
    video: u32,
    audio: u32,
    state: u32,
}

fn step(sys: &mut dyn System, input: &InputState, audio: &mut Vec<i16>) -> Digest {
    sys.run_frame(input);
    audio.clear();
    sys.drain_audio(audio);
    let bytes: Vec<u8> = audio.iter().flat_map(|s| s.to_le_bytes()).collect();
    Digest {
        video: sys.frame().crc32(),
        audio: crc32(&bytes),
        state: crc32(&sys.save_state()),
    }
}

/// Runs `frames` frames on two fresh cores, then a state-restored third one.
fn check(make: &dyn Fn() -> Box<dyn System>, label: &str, frames: u32) {
    let (mut a, mut b) = (make(), make());
    let mut script = Script::new(a.as_ref());
    let half = frames / 2;
    let (mut au_a, mut au_b) = (Vec::new(), Vec::new());
    for f in 0..half {
        let input = script.next_frame(f);
        let da = step(a.as_mut(), &input, &mut au_a);
        let db = step(b.as_mut(), &input, &mut au_b);
        assert_eq!(da, db, "{label}: A and B differ at frame {f}");
    }
    let snapshot = a.save_state();
    let mut c = make();
    c.load_state(&snapshot)
        .expect("state loads in a fresh core");
    let mut au_c = Vec::new();
    for f in half..frames {
        let input = script.next_frame(f);
        let da = step(a.as_mut(), &input, &mut au_a);
        let db = step(b.as_mut(), &input, &mut au_b);
        let dc = step(c.as_mut(), &input, &mut au_c);
        assert_eq!(da, db, "{label}: A and B differ at frame {f}");
        assert_eq!(da, dc, "{label}: A and restored C differ at frame {f}");
    }
}

fn factory_for(path: PathBuf) -> impl Fn() -> Box<dyn System> {
    move || {
        let rom = load_rom(&path).expect("rom loads");
        create_system(&rom).expect("core builds")
    }
}

fn free_rom(rel: &str, frames: u32) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test_roms")
        .join(rel);
    if !path.exists() {
        eprintln!("skipped: {} missing", path.display());
        return;
    }
    check(&factory_for(path), rel, frames);
}

fn user_rom(rel: &str, frames: u32) {
    let path = Path::new(USER_BIN).join(rel);
    if !path.exists() {
        eprintln!("skipped: {} missing", path.display());
        return;
    }
    check(&factory_for(path), rel, frames);
}

#[test]
fn nes_is_deterministic() {
    free_rom("nes/nestest.nes", 600);
}

#[test]
fn nes_mmc3_is_deterministic() {
    free_rom("nes/mmc3_2-details.nes", 600);
}

#[test]
fn gb_is_deterministic() {
    free_rom("gb/cpu_instrs.gb", 600);
}

#[test]
fn gbc_is_deterministic() {
    free_rom("gb/cgb-acid2.gbc", 600);
}

#[test]
fn gba_is_deterministic() {
    free_rom("gba/hello.gba", 600);
}

// The repository ships no free Mega Drive or SNES game ROM (only CPU test data),
// so those systems are covered by the ignored tests below.

#[test]
#[ignore = "needs the user's ROMs"]
fn user_nes_snow_bros() {
    user_rom(r"Games_nes\Snow Brothers!.nes", 1800);
}

#[test]
#[ignore = "needs the user's ROMs"]
fn user_nes_micro_mages() {
    user_rom(r"Games_nes\MicroMages.nes", 1800);
}

#[test]
#[ignore = "needs the user's ROMs"]
fn user_snes_super_mario_world() {
    user_rom(r"Games_snes\Super Mario World (USA).zip", 1800);
}

/// Guards the audio mixer state in save states.
#[test]
#[ignore = "needs the user's ROMs"]
fn user_md_streets_of_rage() {
    user_rom(
        r"sega (genesis.gen)\Bare Knuckle - Ikari no Tekken ~ Streets of Rage (World).zip",
        1800,
    );
}
