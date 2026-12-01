//! Deterministic fake core used by the frontend before real cores exist.

use crate::error::CoreResult;
use crate::input::{Button, InputState};
use crate::state_format::{StateReader, StateWriter, decode_state, encode_state};
use crate::system::{System, SystemInfo, SystemKind};
use crate::video::FrameBuffer;

const WIDTH: u32 = 160;
const HEIGHT: u32 = 144;
const SAMPLE_RATE: u32 = 48_000;
const BAR_WIDTH: u32 = WIDTH / 8;
const SQUARE_SIZE: u32 = 16;
const SQUARE_STEP: i32 = 2;
const TONE_HZ: u32 = 440;
const AMPLITUDE: i16 = 3000;
/// Per-frame accumulator step: 48000 Hz * 10_000 (frame rate is 597_275 / 10_000).
const ACC_STEP: u64 = SAMPLE_RATE as u64 * 10_000;
const ACC_DIVISOR: u64 = 597_275;
const STATE_VERSION: u16 = 1;

const BUTTONS: [Button; 8] = [
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::A,
    Button::B,
    Button::Select,
    Button::Start,
];

const BAR_COLORS: [[u8; 3]; 8] = [
    [255, 255, 255],
    [255, 255, 0],
    [0, 255, 255],
    [0, 255, 0],
    [255, 0, 255],
    [255, 0, 0],
    [0, 0, 255],
    [64, 64, 64],
];

/// Fake system that draws scrolling bars, a movable square and a tone.
#[derive(Debug, Clone)]
pub struct TestPatternSystem {
    frame: FrameBuffer,
    frame_count: u64,
    square_x: i32,
    square_y: i32,
    phase: u32,
    acc: u64,
    audio: Vec<i16>,
}

impl TestPatternSystem {
    /// Creates a system in its power-on state.
    pub fn new() -> Self {
        Self {
            frame: FrameBuffer::new(WIDTH, HEIGHT),
            frame_count: 0,
            square_x: 72,
            square_y: 64,
            phase: 0,
            acc: 0,
            audio: Vec::new(),
        }
    }

    fn draw_bars(&mut self, invert: bool) {
        let offset = (self.frame_count % u64::from(WIDTH)) as u32;
        for x in 0..WIDTH {
            let bar = ((x + offset) % WIDTH) / BAR_WIDTH;
            let [mut r, mut g, mut b] = BAR_COLORS.get(bar as usize).copied().unwrap_or([0; 3]);
            if invert {
                (r, g, b) = (!r, !g, !b);
            }
            for y in 0..HEIGHT {
                self.frame.set_pixel(x, y, [r, g, b, 255]);
            }
        }
    }

    fn draw_square(&mut self) {
        let (x0, y0) = (self.square_x as u32, self.square_y as u32);
        for dy in 0..SQUARE_SIZE {
            for dx in 0..SQUARE_SIZE {
                self.frame.set_pixel(x0 + dx, y0 + dy, [255, 255, 255, 255]);
            }
        }
    }

    fn generate_audio(&mut self, muted: bool) {
        self.acc += ACC_STEP;
        let count = self.acc / ACC_DIVISOR;
        self.acc %= ACC_DIVISOR;
        for _ in 0..count {
            let high = self.phase < SAMPLE_RATE / 2;
            let s = match (muted, high) {
                (true, _) => 0,
                (false, true) => AMPLITUDE,
                (false, false) => -AMPLITUDE,
            };
            self.audio.push(s);
            self.audio.push(s);
            self.phase = (self.phase + TONE_HZ) % SAMPLE_RATE;
        }
    }
}

impl Default for TestPatternSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl System for TestPatternSystem {
    fn info(&self) -> SystemInfo {
        SystemInfo {
            kind: SystemKind::GameBoy,
            width: WIDTH,
            height: HEIGHT,
            frame_rate: 59.7275,
            sample_rate: SAMPLE_RATE,
            buttons: &BUTTONS,
            max_players: 1,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }

    fn run_frame(&mut self, input: &InputState) {
        self.frame_count = self.frame_count.wrapping_add(1);
        let pressed = |b| input.is_pressed(0, b);
        let (dx, dy) = (
            i32::from(pressed(Button::Right)) - i32::from(pressed(Button::Left)),
            i32::from(pressed(Button::Down)) - i32::from(pressed(Button::Up)),
        );
        let moving = [Button::Up, Button::Down, Button::Left, Button::Right]
            .into_iter()
            .any(pressed);
        let max_x = (WIDTH - SQUARE_SIZE) as i32;
        let max_y = (HEIGHT - SQUARE_SIZE) as i32;
        self.square_x = (self.square_x + dx * SQUARE_STEP).clamp(0, max_x);
        self.square_y = (self.square_y + dy * SQUARE_STEP).clamp(0, max_y);
        self.draw_bars(pressed(Button::A));
        if moving {
            self.draw_square();
        }
        self.generate_audio(pressed(Button::B));
    }

    fn frame(&self) -> &FrameBuffer {
        &self.frame
    }

    fn drain_audio(&mut self, out: &mut Vec<i16>) {
        out.append(&mut self.audio);
    }

    fn save_state(&self) -> Vec<u8> {
        let mut w = StateWriter::new();
        w.write_u64(self.frame_count);
        w.write_i32(self.square_x);
        w.write_i32(self.square_y);
        w.write_u32(self.phase);
        w.write_u64(self.acc);
        encode_state(STATE_VERSION, SystemKind::GameBoy, 0, &w.into_bytes())
    }

    fn load_state(&mut self, data: &[u8]) -> CoreResult<()> {
        let (_, payload) = decode_state(data, SystemKind::GameBoy, 0)?;
        let mut r = StateReader::new(payload);
        let frame_count = r.read_u64()?;
        let square_x = r.read_i32()?;
        let square_y = r.read_i32()?;
        let phase = r.read_u32()?;
        let acc = r.read_u64()?;
        self.frame_count = frame_count;
        self.square_x = square_x.clamp(0, (WIDTH - SQUARE_SIZE) as i32);
        self.square_y = square_y.clamp(0, (HEIGHT - SQUARE_SIZE) as i32);
        self.phase = phase % SAMPLE_RATE;
        self.acc = acc % ACC_DIVISOR;
        self.audio.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input_for(i: u64) -> InputState {
        let mut s = InputState::new();
        if i % 3 == 0 {
            s.press(0, Button::Right);
        }
        if i % 5 == 0 {
            s.press(0, Button::A);
        }
        s
    }

    fn run(sys: &mut TestPatternSystem, from: u64, n: u64) -> u32 {
        for i in from..from + n {
            sys.run_frame(&input_for(i));
        }
        sys.frame().crc32()
    }

    #[test]
    fn one_player() {
        let sys = TestPatternSystem::new();
        assert_eq!(sys.info().max_players, 1);
        assert_eq!(sys.players(), 1);
    }

    #[test]
    fn deterministic() {
        let (mut a, mut b) = (TestPatternSystem::new(), TestPatternSystem::default());
        assert_eq!(run(&mut a, 0, 30), run(&mut b, 0, 30));
    }

    #[test]
    fn frames_change() {
        let mut s = TestPatternSystem::new();
        s.run_frame(&InputState::new());
        let c1 = s.frame().crc32();
        s.run_frame(&InputState::new());
        assert_ne!(c1, s.frame().crc32());
    }

    #[test]
    fn audio_count_and_mute() {
        let mut s = TestPatternSystem::new();
        let mut out = Vec::new();
        for _ in 0..60 {
            s.run_frame(&InputState::new());
        }
        s.drain_audio(&mut out);
        assert_eq!(out.len() % 2, 0);
        let expected = 48_000.0 * 60.0 / 59.7275;
        assert!((out.len() as f64 / 2.0 - expected).abs() <= 2.0);
        assert!(out.iter().any(|&v| v != 0));
        let mut again = Vec::new();
        s.drain_audio(&mut again);
        assert!(again.is_empty());

        let mut held = InputState::new();
        held.press(0, Button::B);
        s.run_frame(&held);
        s.drain_audio(&mut again);
        assert!(!again.is_empty() && again.iter().all(|&v| v == 0));
    }

    #[test]
    fn square_clamped() {
        let mut s = TestPatternSystem::new();
        let mut i = InputState::new();
        i.press(0, Button::Left);
        i.press(0, Button::Up);
        for _ in 0..200 {
            s.run_frame(&i);
        }
        assert_eq!(s.frame().pixel(0, 0), Some([255, 255, 255, 255]));
    }

    #[test]
    fn save_load_reproduces() {
        let mut s = TestPatternSystem::new();
        run(&mut s, 0, 7);
        let state = s.save_state();
        let first = run(&mut s, 7, 10);
        s.load_state(&state).unwrap();
        assert_eq!(run(&mut s, 7, 10), first);
    }

    #[test]
    fn load_garbage_fails() {
        let mut s = TestPatternSystem::new();
        assert!(s.load_state(&[1, 2, 3]).is_err());
        assert!(s.load_state(&[0u8; 64]).is_err());
        let bad = encode_state(1, SystemKind::GameBoy, 0, &[1, 2]);
        assert!(s.load_state(&bad).is_err());
    }

    #[test]
    fn is_send() {
        fn check<T: Send>() {}
        check::<TestPatternSystem>();
    }
}
