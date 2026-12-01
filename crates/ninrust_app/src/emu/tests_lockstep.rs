//! Lockstep tests with a tiny deterministic two-player core.

use std::time::{Duration, Instant};

use ninrust_core::{CoreResult, FrameBuffer, InputState, System, SystemInfo, SystemKind};

use super::battery::fake::FakeSystem;
use super::command::{EmuCommand, EmuEvent};
use super::lockstep::Lockstep;
use super::thread::EmuHandle;

struct Core {
    acc: u32,
    frame: FrameBuffer,
}

impl Core {
    fn boxed() -> Box<dyn System> {
        Box::new(Core {
            acc: 1,
            frame: FrameBuffer::new(8, 8),
        })
    }
}

impl System for Core {
    fn info(&self) -> SystemInfo {
        SystemInfo {
            kind: SystemKind::GameBoy,
            width: 8,
            height: 8,
            frame_rate: 600.0,
            sample_rate: 44_100,
            buttons: &[],
            max_players: 2,
        }
    }
    fn players(&self) -> u8 {
        2
    }
    fn reset(&mut self) {}
    fn run_frame(&mut self, input: &InputState) {
        let mix = u32::from(input.mask(0)) + u32::from(input.mask(1)) * 7 + 1;
        self.acc = self.acc.wrapping_mul(31).wrapping_add(mix);
        let bytes = self.acc.to_le_bytes();
        for (i, px) in self.frame.pixels_mut().iter_mut().enumerate() {
            *px = bytes[i % 4];
        }
    }
    fn frame(&self) -> &FrameBuffer {
        &self.frame
    }
    fn drain_audio(&mut self, _out: &mut Vec<i16>) {}
    fn save_state(&self) -> Vec<u8> {
        self.acc.to_le_bytes().to_vec()
    }
    fn load_state(&mut self, data: &[u8]) -> CoreResult<()> {
        if let Ok(b) = <[u8; 4]>::try_from(data) {
            self.acc = u32::from_le_bytes(b);
        }
        Ok(())
    }
}

fn spawn() -> EmuHandle {
    EmuHandle::spawn(Core::boxed(), None, None).expect("spawn")
}

fn input(h: &EmuHandle, frame: u32, player: u8, mask: u16) {
    h.send(EmuCommand::NetInput {
        frame,
        player,
        mask,
    });
}

/// Collects `n` NetFrame events (frame, crc), or fewer on timeout.
fn net_frames(h: &EmuHandle, n: usize) -> Vec<(u32, u32)> {
    let start = Instant::now();
    let mut out = Vec::new();
    while out.len() < n && start.elapsed() < Duration::from_secs(3) {
        match h.try_event() {
            Some(EmuEvent::NetFrame { frame, crc }) => out.push((frame, crc)),
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(2)),
        }
    }
    out
}

fn feed(h: &EmuHandle, range: std::ops::Range<u32>) {
    for f in range {
        input(h, f, 0, (f * 3 + 1) as u16);
        input(h, f, 1, (f * 5 + 2) as u16);
    }
}

fn shared_number(h: &EmuHandle) -> u64 {
    h.with_frame(|f| f.number).unwrap_or(0)
}

#[test]
fn buffer_reorders_and_reports_missing() {
    let mut ls = Lockstep::new(0, 2);
    ls.push(0, 1, 0, 9);
    ls.push(0, 0, 1, 4);
    assert_eq!(ls.missing(0), 0b01);
    ls.push(0, 0, 0, 3);
    let i = ls.take(0).expect("ready");
    assert_eq!((i.mask(0), i.mask(1)), (3, 4));
    assert_eq!(ls.missing(1), 0b10);
    assert!(ls.take(1).is_none());
}

#[test]
fn buffer_delay_uses_empty_input() {
    let mut ls = Lockstep::new(2, 2);
    ls.push(0, 0, 0, 77);
    assert_eq!(ls.missing(0), 0);
    assert_eq!(ls.take(0).map(|i| i.mask(0)), Some(0));
    assert_eq!(ls.missing(2), 0b11);
}

#[test]
fn without_inputs_thread_waits_and_reports_stall() {
    let h = spawn();
    h.send(EmuCommand::NetBegin { delay: 0 });
    let start = Instant::now();
    let mut stalled = None;
    while start.elapsed() < Duration::from_secs(3) && stalled.is_none() {
        if let Some(EmuEvent::NetStalled { frame, missing }) = h.try_event() {
            stalled = Some((frame, missing));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(stalled, Some((0, 0b11)));
    assert_eq!(shared_number(&h), 0);
}

#[test]
fn runs_exactly_the_frames_with_inputs() {
    let h = spawn();
    h.send(EmuCommand::NetBegin { delay: 0 });
    feed(&h, 0..10);
    input(&h, 10, 0, 1); // player 1 missing for frame 10
    let frames = net_frames(&h, 10);
    assert_eq!(frames.len(), 10);
    assert!(frames.iter().enumerate().all(|(i, f)| f.0 == i as u32));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(shared_number(&h), 10);
}

#[test]
fn delay_frames_need_no_input() {
    let h = spawn();
    h.send(EmuCommand::NetBegin { delay: 2 });
    feed(&h, 2..3);
    assert_eq!(net_frames(&h, 3).len(), 3);
}

#[test]
fn out_of_order_inputs_match_ordered_ones() {
    let a = spawn();
    let b = spawn();
    a.send(EmuCommand::NetBegin { delay: 0 });
    b.send(EmuCommand::NetBegin { delay: 0 });
    feed(&a, 0..8);
    for f in (0..8).rev() {
        input(&b, f, 1, (f * 5 + 2) as u16);
        input(&b, f, 0, (f * 3 + 1) as u16);
    }
    let fa = net_frames(&a, 8);
    let fb = net_frames(&b, 8);
    assert_eq!(fa.len(), 8);
    assert_eq!(fa, fb);
}

#[test]
fn capture_and_load_state_in_other_thread() {
    let a = spawn();
    a.send(EmuCommand::NetBegin { delay: 0 });
    feed(&a, 0..10);
    assert_eq!(net_frames(&a, 10).len(), 10);
    a.send(EmuCommand::CaptureState);
    let start = Instant::now();
    let mut captured = None;
    while captured.is_none() && start.elapsed() < Duration::from_secs(3) {
        if let Some(EmuEvent::StateCaptured { frame, state, sram }) = a.try_event() {
            captured = Some((frame, state, sram));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let (frame, state, sram) = captured.expect("captured");
    assert_eq!(frame, 10);
    let b = spawn();
    b.send(EmuCommand::NetBegin { delay: 0 });
    b.send(EmuCommand::LoadStateBytes { frame, state, sram });
    feed(&a, 10..15);
    feed(&b, 10..15);
    let fa = net_frames(&a, 5);
    let fb = net_frames(&b, 5);
    assert_eq!(fa.len(), 5);
    assert_eq!(fa, fb);
    assert_eq!(fa[0].0, 10);
}

#[test]
fn load_then_begin_keeps_the_loaded_frame() {
    let h = spawn();
    h.send(EmuCommand::LoadStateBytes {
        frame: 124,
        state: 5u32.to_le_bytes().to_vec(),
        sram: None,
    });
    h.send(EmuCommand::NetBegin { delay: 3 });
    // Zero inputs for the delay window, then the real ones from 127.
    for f in 124..127 {
        input(&h, f, 0, 0);
        input(&h, f, 1, 0);
    }
    feed(&h, 127..132);
    let frames = net_frames(&h, 8);
    let numbers: Vec<u32> = frames.iter().map(|f| f.0).collect();
    assert_eq!(numbers, (124..132).collect::<Vec<u32>>());
}

#[test]
fn buffer_delay_window_is_relative_to_start() {
    let mut ls = Lockstep::starting_at(3, 2, 124);
    assert_eq!(ls.missing(124), 0);
    assert_eq!(ls.missing(126), 0);
    assert_eq!(ls.missing(127), 0b11);
    ls.push(124, 126, 0, 9); // inside the window: never used
    assert_eq!(ls.take(126).map(|i| i.mask(0)), Some(0));
}

#[test]
fn net_end_returns_to_free_running() {
    let h = spawn();
    h.send(EmuCommand::NetBegin { delay: 0 });
    std::thread::sleep(Duration::from_millis(50));
    h.send(EmuCommand::NetEnd);
    let start = Instant::now();
    while shared_number(&h) < 20 && start.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(shared_number(&h) >= 20);
}

#[test]
fn battery_writes_can_be_disabled() {
    let dir = std::env::temp_dir()
        .join("ninrust-tests")
        .join(format!("lockstep-{}", std::process::id()));
    let sav = dir.join("guest.sav");
    let sys = Box::new(FakeSystem::new(Some(vec![1, 2, 3]), true));
    let mut h = EmuHandle::spawn(sys, None, Some(sav.clone())).expect("spawn");
    h.send(EmuCommand::SetBatteryWrites(false));
    let start = Instant::now();
    while shared_number(&h) < 130 && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(shared_number(&h) >= 130);
    h.shutdown();
    assert!(!sav.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
