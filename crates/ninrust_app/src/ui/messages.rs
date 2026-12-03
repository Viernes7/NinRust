//! Transient status messages overlaid on the screen (no panel, no background).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, FontId, Id, LayerId, Order, Pos2};

use super::theme;
use crate::logging;

/// Maximum number of messages kept; the oldest are dropped.
pub const MAX_MESSAGES: usize = 50;

/// Maximum number of messages drawn at once.
pub const MAX_VISIBLE: usize = 5;
/// Time a message stays on screen.
pub const LIFETIME: Duration = Duration::from_secs(3);
/// Length of the fade-out at the end of the lifetime.
pub const FADE: Duration = Duration::from_millis(500);

/// Opacity for a message of the given age; `None` means expired.
pub fn alpha_for_age(age: Duration) -> Option<f32> {
    if age >= LIFETIME {
        return None;
    }
    let fade_start = LIFETIME - FADE;
    if age <= fade_start {
        return Some(1.0);
    }
    Some(((LIFETIME - age).as_secs_f32() / FADE.as_secs_f32()).clamp(0.0, 1.0))
}

/// Severity of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Informational.
    Info,
    /// Something was adjusted or is degraded.
    Warning,
    /// An operation failed.
    Error,
}

/// One message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Severity.
    pub level: Level,
    /// Text shown to the user.
    pub text: String,
    /// Creation instant.
    pub created: Instant,
}

/// Bounded message list (oldest first).
#[derive(Debug, Default)]
pub struct Messages {
    items: VecDeque<Message>,
}

impl Messages {
    /// Creates an empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a message; warnings and errors are also logged.
    pub fn push(&mut self, level: Level, text: impl Into<String>) {
        let text = text.into();
        match level {
            Level::Info => {}
            Level::Warning => logging::warn(&text),
            Level::Error => logging::error(&text),
        }
        self.items.push_back(Message {
            level,
            text,
            created: Instant::now(),
        });
        while self.items.len() > MAX_MESSAGES {
            self.items.pop_front();
        }
    }

    /// Adds an informational message.
    pub fn info(&mut self, text: impl Into<String>) {
        self.push(Level::Info, text);
    }

    /// Adds a warning.
    pub fn warn(&mut self, text: impl Into<String>) {
        self.push(Level::Warning, text);
    }

    /// Adds an error.
    pub fn error(&mut self, text: impl Into<String>) {
        self.push(Level::Error, text);
    }

    /// Removes every message.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Whether there are no messages.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Number of messages kept.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Iterates from oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = &Message> {
        self.items.iter()
    }

    /// Messages younger than the lifetime with their alpha, oldest first,
    /// at most `MAX_VISIBLE` (the newest ones).
    pub fn visible_at(&self, now: Instant) -> impl Iterator<Item = (&Message, f32)> {
        let live: Vec<(&Message, f32)> = self
            .items
            .iter()
            .filter_map(|m| {
                let age = now.saturating_duration_since(m.created);
                alpha_for_age(age).map(|a| (m, a))
            })
            .collect();
        let skip = live.len().saturating_sub(MAX_VISIBLE);
        live.into_iter().skip(skip)
    }

    /// Draws the visible messages over the screen; does nothing when empty.
    pub fn show(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.items
            .retain(|m| alpha_for_age(now.saturating_duration_since(m.created)).is_some());
        if self.items.is_empty() {
            return;
        }
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("messages")));
        let font = FontId::proportional(14.0);
        let line = 18.0;
        let rect = ctx.screen_rect();
        let mut y = rect.bottom() - 8.0;
        let visible: Vec<(&Message, f32)> = self.visible_at(now).collect();
        for (m, alpha) in visible.iter().rev() {
            let base = match m.level {
                Level::Info => theme::TEXT,
                Level::Warning => theme::ACCENT,
                Level::Error => theme::ERROR,
            };
            let x = rect.left() + 8.0;
            let shadow = Color32::from_black_alpha((180.0 * alpha) as u8);
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                painter.text(
                    Pos2::new(x + dx, y + dy),
                    Align2::LEFT_BOTTOM,
                    &m.text,
                    font.clone(),
                    shadow,
                );
            }
            let color = base.gamma_multiply(*alpha);
            painter.text(
                Pos2::new(x, y),
                Align2::LEFT_BOTTOM,
                &m.text,
                font.clone(),
                color,
            );
            y -= line;
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}

#[cfg(test)]
#[path = "tests_messages.rs"]
mod tests_messages;
