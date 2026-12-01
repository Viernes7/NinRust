//! The emulation loop, including the lockstep (netplay) frame stepping.

use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use ninrust_core::InputState;

use super::command::{EmuCommand, EmuEvent};
use super::lockstep::Lockstep;
use super::pacing::{FramePacer, PaceAction, audio_needs_frame};
use super::thread::Worker;
use crate::logging;

/// Maximum frames run in a row before commands are checked again.
const MAX_FRAMES_PER_BURST: u32 = 3;
/// How long a paused thread waits for a command.
const PAUSE_POLL: Duration = Duration::from_millis(50);
/// How long a lockstep stall waits for a command or input.
const NET_POLL: Duration = Duration::from_millis(20);
/// Sleep used while the audio queue is full.
const AUDIO_WAIT: Duration = Duration::from_millis(1);
/// Longest single sleep in the clock-paced fallback.
const MAX_PACE_SLEEP: Duration = Duration::from_millis(5);

impl Worker {
    /// True for commands that would desynchronize a lockstep session.
    fn blocked_in_lockstep(cmd: &EmuCommand) -> bool {
        matches!(
            cmd,
            EmuCommand::Pause
                | EmuCommand::Resume
                | EmuCommand::Reset
                | EmuCommand::LoadState { .. }
                | EmuCommand::StartRecording { .. }
                | EmuCommand::PlayReplay { .. }
        )
    }

    /// Handles the network commands; returns the command back if it is not one.
    pub(super) fn apply_net(&mut self, cmd: EmuCommand) -> Option<EmuCommand> {
        if self.net.is_some() && Self::blocked_in_lockstep(&cmd) {
            let _ = self.events.send(EmuEvent::Notice(
                "Command ignored while a netplay session is active".into(),
            ));
            return None;
        }
        match cmd {
            EmuCommand::NetBegin { delay } => {
                self.finish_recording();
                self.end_playback();
                self.paused = false;
                // A state load fixes the first lockstep frame; otherwise start at 0.
                let start = self.net_start.take().unwrap_or(0);
                self.frame_no = start;
                self.net = Some(Lockstep::starting_at(delay, self.system.players(), start));
            }
            EmuCommand::NetInput {
                frame,
                player,
                mask,
            } => {
                let current = self.frame_no;
                if let Some(net) = self.net.as_mut() {
                    net.push(current, frame, player, mask);
                }
            }
            EmuCommand::NetEnd => {
                self.net = None;
                self.net_start = None;
            }
            EmuCommand::CaptureState => {
                let state = self.system.save_state();
                let sram = self.system.battery_ram().map(<[u8]>::to_vec);
                let frame = self.frame_no;
                let _ = self
                    .events
                    .send(EmuEvent::StateCaptured { frame, state, sram });
            }
            EmuCommand::LoadStateBytes { frame, state, sram } => {
                self.load_state_bytes(frame, &state, sram.as_deref());
            }
            EmuCommand::SetBatteryWrites(on) => {
                if let Some(saver) = self.battery.as_mut() {
                    saver.set_enabled(on);
                }
            }
            other => return Some(other),
        }
        None
    }

    fn load_state_bytes(&mut self, frame: u32, state: &[u8], sram: Option<&[u8]>) {
        let mut result = self.system.load_state(state);
        if result.is_ok()
            && let Some(ram) = sram
        {
            result = self.system.load_battery_ram(ram);
        }
        match result {
            Ok(()) => {
                self.frame_no = frame;
                match self.net.as_mut() {
                    Some(net) => net.restart_at(frame),
                    None => self.net_start = Some(frame),
                }
            }
            Err(e) => {
                let msg = format!("Could not load the received state: {e}");
                logging::error(&msg);
                let _ = self.events.send(EmuEvent::Error(msg));
            }
        }
    }

    /// True when a lockstep session has every input for the next frame.
    fn net_ready(&self) -> bool {
        self.net
            .as_ref()
            .is_none_or(|n| n.missing(self.frame_no) == 0)
    }

    /// Input of the next lockstep frame, or `None` outside lockstep.
    pub(super) fn take_net_input(&mut self) -> Option<InputState> {
        let frame = self.frame_no;
        self.net.as_mut()?.take(frame)
    }

    /// Waits for a command or for inputs; false when the channel closed.
    fn wait_for_net(&mut self) -> bool {
        match self.commands.recv_timeout(NET_POLL) {
            Ok(cmd) => self.apply(cmd),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return false,
        }
        let frame = self.frame_no;
        if let Some(missing) = self.net.as_mut().and_then(|n| n.poll_stall(frame)) {
            let _ = self.events.send(EmuEvent::NetStalled { frame, missing });
        }
        true
    }

    pub(super) fn run_loop(&mut self, frame_rate: f64) {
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
            if !self.net_ready() {
                if !self.wait_for_net() {
                    return;
                }
                continue;
            }
            for _ in 0..MAX_FRAMES_PER_BURST {
                if !self.net_ready() || !self.step(&mut pacer, clock, &mut samples) {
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
}
