//! The emulation thread and the handle the UI uses to drive it.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ninrust_core::{FrameBuffer, InputState, System};

use super::battery::BatterySaver;
use super::command::{EmuCommand, EmuEvent};
use super::pacing::{FramePacer, PaceAction, audio_needs_frame};
use super::replay_run::{Player, Recorder};
use super::state_io;
use crate::audio::AudioSink;
use crate::error::{AppError, AppResult};
use crate::{logging, texts};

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
    /// With `battery`, dirty battery RAM is written to that file periodically
    /// and when the thread stops.
    pub fn spawn(
        system: Box<dyn System>,
        audio: Option<AudioSink>,
        battery: Option<PathBuf>,
    ) -> AppResult<EmuHandle> {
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
            events: event_tx,
            shared: Arc::clone(&shared),
            input: InputState::new(),
            paused: false,
            quit: false,
            battery: battery.map(BatterySaver::new),
            battery_error_reported: false,
            recorder: None,
            player: None,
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
    events: Sender<EmuEvent>,
    shared: Arc<Mutex<SharedFrame>>,
    input: InputState,
    paused: bool,
    quit: bool,
    battery: Option<BatterySaver>,
    battery_error_reported: bool,
    recorder: Option<Recorder>,
    player: Option<Player>,
}

impl Worker {
    fn apply(&mut self, cmd: EmuCommand) {
        match cmd {
            EmuCommand::SetInput(input) => self.input = input,
            EmuCommand::Pause => self.paused = true,
            EmuCommand::Resume => self.paused = false,
            EmuCommand::Reset => {
                self.finish_recording();
                self.end_playback();
                self.system.reset();
            }
            EmuCommand::SaveState { slot, path } => {
                let event = match state_io::save_to(self.system.as_ref(), &path) {
                    Ok(()) => EmuEvent::StateSaved(slot),
                    Err(e) => self.state_error(slot, &e),
                };
                let _ = self.events.send(event);
            }
            EmuCommand::LoadState { slot, path } => {
                self.finish_recording();
                self.end_playback();
                let event = match state_io::load_from(self.system.as_mut(), &path) {
                    Ok(true) => EmuEvent::StateLoaded(slot),
                    Ok(false) => EmuEvent::Notice(texts::state_slot_empty(slot)),
                    Err(e) => self.state_error(slot, &e),
                };
                let _ = self.events.send(event);
            }
            EmuCommand::StartRecording { path } => {
                self.finish_recording();
                self.end_playback();
                self.recorder = Some(Recorder::start(self.system.as_ref(), path));
                let _ = self.events.send(EmuEvent::RecordingStarted);
            }
            EmuCommand::StopRecording => self.finish_recording(),
            EmuCommand::PlayReplay { path } => self.play_replay(&path),
            EmuCommand::Quit => self.quit = true,
        }
    }

    /// Writes the active recording (if any) and reports the result.
    fn finish_recording(&mut self) {
        let Some(rec) = self.recorder.take() else {
            return;
        };
        let event = match rec.finish(self.system.as_ref()) {
            Ok(r) => {
                logging::info(&texts::recording_saved(
                    &r.path.display().to_string(),
                    r.frames,
                    r.frame_crc32,
                ));
                EmuEvent::RecordingSaved {
                    path: r.path,
                    frames: r.frames,
                    frame_crc32: r.frame_crc32,
                }
            }
            Err(e) => replay_error(&e),
        };
        let _ = self.events.send(event);
    }

    /// Stops the active playback (if any) and reports it.
    fn end_playback(&mut self) {
        let Some(player) = self.player.take() else {
            return;
        };
        let frames = player.played();
        let frame_crc32 = self.system.frame().crc32();
        logging::info(&texts::playback_finished(frames, frame_crc32));
        let _ = self.events.send(EmuEvent::PlaybackFinished {
            frames,
            frame_crc32,
        });
    }

    fn play_replay(&mut self, path: &std::path::Path) {
        self.finish_recording();
        self.end_playback();
        let result = Player::open(path).and_then(|p| p.start(self.system.as_mut()).map(|()| p));
        let event = match result {
            Ok(player) => {
                let frames = player.total();
                self.player = Some(player);
                logging::info(&texts::playback_started(frames));
                EmuEvent::PlaybackStarted { frames }
            }
            Err(e) => replay_error(&e),
        };
        let _ = self.events.send(event);
    }

    /// Input for the next frame: the replay's during playback, else live.
    fn frame_input(&mut self) -> InputState {
        let next = self.player.as_mut().map(Player::next_input);
        let input = match next {
            Some(Some(input)) => input,
            Some(None) => {
                self.end_playback();
                self.input
            }
            None => self.input,
        };
        if let Some(rec) = self.recorder.as_mut()
            && !rec.record(input)
        {
            self.finish_recording();
        }
        input
    }

    fn state_error(&self, slot: u8, e: &AppError) -> EmuEvent {
        let msg = texts::state_failed(slot, &e.to_string());
        logging::error(&msg);
        EmuEvent::Error(msg)
    }

    /// Flushes battery RAM, reporting only the first failure of a streak.
    fn flush_battery(&mut self, periodic: bool) {
        let Some(saver) = self.battery.as_mut() else {
            return;
        };
        let result = if periodic {
            saver.on_frame(self.system.as_mut())
        } else {
            saver.flush(self.system.as_mut())
        };
        match result {
            Ok(true) => self.battery_error_reported = false,
            Ok(false) => {}
            Err(e) => {
                let msg = texts::battery_save_failed(&e.to_string());
                logging::error(&msg);
                if !self.battery_error_reported {
                    self.battery_error_reported = true;
                    let _ = self.events.send(EmuEvent::Error(msg));
                }
            }
        }
    }

    fn run(mut self, frame_rate: f64) {
        self.run_loop(frame_rate);
        self.finish_recording();
        self.flush_battery(false);
    }

    fn run_loop(&mut self, frame_rate: f64) {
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
        let input = self.frame_input();
        self.system.run_frame(&input);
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
        drop(shared);
        if self.player.is_some() {
            let _ = self.system.take_battery_dirty();
        } else {
            self.flush_battery(true);
        }
    }
}

fn replay_error(e: &AppError) -> EmuEvent {
    let msg = texts::replay_failed(&e.to_string());
    logging::error(&msg);
    EmuEvent::Error(msg)
}

#[cfg(test)]
#[path = "thread_tests.rs"]
mod tests;
