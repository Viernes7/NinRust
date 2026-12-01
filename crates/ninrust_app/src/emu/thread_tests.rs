use super::*;
use crate::emu::battery::fake::FakeSystem;
use crate::emu::factory::test_pattern;
use std::path::Path;
use std::time::{Duration, Instant};

fn number(h: &EmuHandle) -> u64 {
    h.with_frame(|f| f.number).unwrap_or(0)
}

fn wait_until(h: &EmuHandle, target: u64) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        if number(h) >= target {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn runs_pauses_resumes_and_shuts_down() {
    let mut h = EmuHandle::spawn(test_pattern(), None, None).expect("spawn");
    assert!(wait_until(&h, 30), "frames did not advance");
    h.send(EmuCommand::Pause);
    std::thread::sleep(Duration::from_millis(150));
    let paused_at = number(&h);
    std::thread::sleep(Duration::from_millis(300));
    assert!(number(&h) <= paused_at + 3);
    h.send(EmuCommand::Resume);
    assert!(wait_until(&h, paused_at + 10), "did not resume");
    let start = Instant::now();
    h.shutdown();
    h.shutdown();
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn drop_joins_without_hanging() {
    let h = EmuHandle::spawn(test_pattern(), None, None).expect("spawn");
    let start = Instant::now();
    drop(h);
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn frame_has_pixels_and_events_are_empty() {
    let h = EmuHandle::spawn(test_pattern(), None, None).expect("spawn");
    assert!(wait_until(&h, 1));
    let len = h.with_frame(|f| f.frame.pixels().len()).unwrap_or(0);
    assert_eq!(len, 160 * 144 * 4);
    assert!(h.try_event().is_none());
}

fn tmp(name: &str) -> PathBuf {
    std::env::temp_dir()
        .join("ninrust-tests")
        .join(format!("thread-{}", std::process::id()))
        .join(name)
}

fn next_event(h: &EmuHandle) -> Option<EmuEvent> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        if let Some(e) = h.try_event() {
            return Some(e);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

#[test]
fn save_then_load_state_events() {
    let path = tmp("slot1.state");
    let h = EmuHandle::spawn(test_pattern(), None, None).expect("spawn");
    h.send(EmuCommand::SaveState {
        slot: 1,
        path: path.clone(),
    });
    assert!(matches!(next_event(&h), Some(EmuEvent::StateSaved(1))));
    h.send(EmuCommand::LoadState { slot: 1, path });
    assert!(matches!(next_event(&h), Some(EmuEvent::StateLoaded(1))));
}

#[test]
fn load_missing_state_gives_notice() {
    let h = EmuHandle::spawn(test_pattern(), None, None).expect("spawn");
    h.send(EmuCommand::LoadState {
        slot: 2,
        path: tmp("missing.state"),
    });
    assert!(matches!(next_event(&h), Some(EmuEvent::Notice(_))));
}

#[test]
fn shutdown_flushes_dirty_battery() {
    let path = tmp("flush.sav");
    let _ = std::fs::remove_file(&path);
    let sys = Box::new(FakeSystem::new(Some(vec![4, 5, 6]), true));
    let mut h = EmuHandle::spawn(sys, None, Some(path.clone())).expect("spawn");
    h.send(EmuCommand::Pause);
    h.shutdown();
    let _: &Path = path.as_path();
    assert_eq!(std::fs::read(&path).unwrap(), vec![4, 5, 6]);
}

fn wait_event(h: &EmuHandle, pred: impl Fn(&EmuEvent) -> bool) -> Option<EmuEvent> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        match h.try_event() {
            Some(e) if pred(&e) => return Some(e),
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    None
}

fn record_short(h: &EmuHandle, path: &Path) -> (u32, u32) {
    h.send(EmuCommand::StartRecording {
        path: path.to_path_buf(),
    });
    assert!(wait_event(h, |e| *e == EmuEvent::RecordingStarted).is_some());
    for i in 0..4u16 {
        let mut input = InputState::new();
        input.set_mask(0, 1 << (i % 3));
        h.send(EmuCommand::SetInput(input));
        let n = number(h);
        assert!(wait_until(h, n + 10));
    }
    h.send(EmuCommand::StopRecording);
    match wait_event(h, |e| matches!(e, EmuEvent::RecordingSaved { .. })) {
        Some(EmuEvent::RecordingSaved {
            frames,
            frame_crc32,
            ..
        }) => (frames, frame_crc32),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn record_then_playback_is_deterministic() {
    let path = tmp("a.rpl");
    let h = EmuHandle::spawn(test_pattern(), None, None).expect("spawn");
    let (frames, crc) = record_short(&h, &path);
    assert!(frames > 0);
    let data = std::fs::read(&path).expect("file");
    assert_eq!(
        ninrust_core::Replay::decode(&data).expect("decode").len(),
        frames as usize
    );
    h.send(EmuCommand::PlayReplay { path });
    let started = wait_event(&h, |e| matches!(e, EmuEvent::PlaybackStarted { .. }));
    assert_eq!(started, Some(EmuEvent::PlaybackStarted { frames }));
    match wait_event(&h, |e| matches!(e, EmuEvent::PlaybackFinished { .. })) {
        Some(EmuEvent::PlaybackFinished {
            frames: f,
            frame_crc32,
        }) => {
            assert_eq!(f, frames);
            assert_eq!(frame_crc32, crc);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn play_missing_replay_gives_error() {
    let h = EmuHandle::spawn(test_pattern(), None, None).expect("spawn");
    h.send(EmuCommand::PlayReplay {
        path: tmp("nope.rpl"),
    });
    assert!(matches!(next_event(&h), Some(EmuEvent::Error(_))));
}

#[test]
fn quit_while_recording_writes_file() {
    let path = tmp("quit.rpl");
    let _ = std::fs::remove_file(&path);
    let mut h = EmuHandle::spawn(test_pattern(), None, None).expect("spawn");
    h.send(EmuCommand::StartRecording { path: path.clone() });
    assert!(wait_until(&h, 5));
    h.shutdown();
    let data = std::fs::read(&path).expect("file");
    assert!(ninrust_core::Replay::decode(&data).is_ok());
}
