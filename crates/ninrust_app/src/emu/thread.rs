//! The emulation thread and the handle the UI uses to drive it.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ninrust_core::{FrameBuffer, InputState, System};

use super::command::{EmuCommand, EmuEvent};
use super::pacing::{FramePacer, PaceAction, audio_needs_frame};
use crate::audio::AudioSink;
use crate::error::{AppError, AppResult};

/// Maximum frames run in a row before commands are checked again.
const MAX_FRAMES_PER_BURST: u32 = 3;
/// How long a paused thread waits for a command.
const PAUSE_POLL: Duration = Duration::from_millis(50);
/// Sleep used while the audio queue is full.
const AUDIO_WAIT: Duration = Duration::from_millis(1);
/// Longest single sleep in the clock-paced fallback.
const MAX_PACE_SLEEP: Duration = Duration::from_millis(5);

/// Latest frame published by the emulation thread.
#[derive(Debug, Clone)]
pub struct SharedFrame {
    /// Copy of the last completed frame.
    pub frame: FrameBuffer,
    /// Number of frames emulated so far.
    pub number: u64,
}

/// UI-side handle to a running emulation thread.
pub struct EmuHandle {
    commands: Sender<EmuCommand>,
    events: Receiver<EmuEvent>,
    shared: Arc<Mutex<SharedFrame>>,
    join: Option<JoinHandle<()>>,
}

impl EmuHandle {
    /// Starts the emulation thread, which takes ownership of `system`/`audio`.
    pub fn spawn(system: Box<dyn System>, audio: Option<AudioSink>) -> AppResult<EmuHandle> {
        let info = system.info();
        let shared = Arc::new(Mutex::new(SharedFrame {
            frame: FrameBuffer::new(info.width, info.height),
            number: 0,
        }));
        let (commands, command_rx) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        let worker = Worker {
            system,
            audio,
            commands: command_rx,
            _events: event_tx,
            shared: Arc::clone(&shared),
            input: InputState::new(),
            paused: false,
            quit: false,
        };
        let join = std::thread::Builder::new()
            .name("ninrust-emu".into())
            .spawn(move || worker.run(info.frame_rate))
            .map_err(|e| AppError::io("ninrust-emu thread", e))?;
        Ok(EmuHandle {
            commands,
            events,
            shared,
            join: Some(join),
        })
    }

    /// Sends a command; a closed channel is ignored.
    pub fn send(&self, cmd: EmuCommand) {
        let _ = self.commands.send(cmd);
    }

    /// Returns the next pending event, if any.
    pub fn try_event(&self) -> Option<EmuEvent> {
        self.events.try_recv().ok()
    }

    /// Runs `f` on the latest shared frame while holding the lock briefly.
    pub fn with_frame<R>(&self, f: impl FnOnce(&SharedFrame) -> R) -> Option<R> {
        let guard = lock(&self.shared);
        Some(f(&guard))
    }

    /// Stops the thread and waits for it. Safe to call repeatedly.
    pub fn shutdown(&mut self) {
        if let Some(join) = self.join.take() {
            let _ = self.commands.send(EmuCommand::Quit);
            let _ = join.join();
        }
    }
}

impl Drop for EmuHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn lock(shared: &Mutex<SharedFrame>) -> MutexGuard<'_, SharedFrame> {
    shared.lock().unwrap_or_else(|p| p.into_inner())
}

struct Worker {
    system: Box<dyn System>,
    audio: Option<AudioSink>,
    commands: Receiver<EmuCommand>,
    _events: Sender<EmuEvent>,
    shared: Arc<Mutex<SharedFrame>>,
    input: InputState,
    paused: bool,
    quit: bool,
}

impl Worker {
    fn apply(&mut self, cmd: EmuCommand) {
        match cmd {
            EmuCommand::SetInput(input) => self.input = input,
            EmuCommand::Pause => self.paused = true,
            EmuCommand::Resume => self.paused = false,
            EmuCommand::Reset => self.system.reset(),
            EmuCommand::Quit => self.quit = true,
        }
    }

    fn run(mut self, frame_rate: f64) {
        let clock = Instant::now();
        let mut pacer = FramePacer::new(frame_rate);
        let mut was_paused = false;
        let mut samples: Vec<i16> = Vec::new();
        while !self.quit {
            loop {
                match self.commands.try_recv() {
                    Ok(cmd) => self.apply(cmd),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            if self.quit {
                return;
            }
            if self.paused {
                was_paused = true;
                match self.commands.recv_timeout(PAUSE_POLL) {
                    Ok(cmd) => self.apply(cmd),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                continue;
            }
            if was_paused {
                pacer.reset(clock.elapsed());
                was_paused = false;
            }
            for _ in 0..MAX_FRAMES_PER_BURST {
                if !self.step(&mut pacer, clock, &mut samples) {
                    break;
                }
            }
        }
    }

    /// Runs one frame if due; returns false after sleeping instead.
    fn step(&mut self, pacer: &mut FramePacer, clock: Instant, samples: &mut Vec<i16>) -> bool {
        let due = match &self.audio {
            Some(sink) => {
                let due = audio_needs_frame(sink.queued_samples(), sink.target_samples());
                if !due {
                    std::thread::sleep(AUDIO_WAIT);
                }
                due
            }
            None => match pacer.next_action(clock.elapsed()) {
                PaceAction::RunFrame => true,
                PaceAction::Sleep(d) => {
                    std::thread::sleep(d.min(MAX_PACE_SLEEP));
                    false
                }
            },
        };
        if due {
            self.run_one_frame(samples);
        }
        due
    }

    fn run_one_frame(&mut self, samples: &mut Vec<i16>) {
        self.system.run_frame(&self.input);
        samples.clear();
        self.system.drain_audio(samples);
        if let Some(sink) = self.audio.as_mut() {
            sink.push(samples);
        }
        let frame = self.system.frame();
        let mut shared = lock(&self.shared);
        if shared.frame.width() != frame.width() || shared.frame.height() != frame.height() {
            shared.frame = FrameBuffer::new(frame.width(), frame.height());
        }
        let dst = shared.frame.pixels_mut();
        let src = frame.pixels();
        if dst.len() == src.len() {
            dst.copy_from_slice(src);
        }
        shared.number += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emu::factory::test_pattern;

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
        let mut h = EmuHandle::spawn(test_pattern(), None).expect("spawn");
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
        let h = EmuHandle::spawn(test_pattern(), None).expect("spawn");
        let start = Instant::now();
        drop(h);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn frame_has_pixels_and_events_are_empty() {
        let h = EmuHandle::spawn(test_pattern(), None).expect("spawn");
        assert!(wait_until(&h, 1));
        let len = h.with_frame(|f| f.frame.pixels().len()).unwrap_or(0);
        assert_eq!(len, 160 * 144 * 4);
        assert!(h.try_event().is_none());
    }
}
