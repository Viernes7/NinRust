//! Message list shown at the bottom of the window.

use std::collections::VecDeque;

use eframe::egui::{self, RichText};

use super::theme;
use crate::logging;

/// Maximum number of messages kept; the oldest are dropped.
pub const MAX_MESSAGES: usize = 50;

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
        self.items.push_back(Message { level, text });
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

    /// Draws the bottom panel; does nothing when empty.
    pub fn show(&mut self, ctx: &egui::Context) {
        if self.is_empty() {
            return;
        }
        let mut clear = false;
        egui::TopBottomPanel::bottom("messages").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Clear").clicked() {
                    clear = true;
                }
            });
            egui::ScrollArea::vertical()
                .max_height(110.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for m in self.items.iter() {
                        let color = match m.level {
                            Level::Info => theme::TEXT,
                            Level::Warning => theme::ACCENT,
                            Level::Error => theme::ERROR,
                        };
                        let label = egui::Label::new(RichText::new(&m.text).color(color));
                        ui.add(label.selectable(true));
                    }
                });
        });
        if clear {
            self.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_at_most_fifty_in_order() {
        let mut m = Messages::new();
        for i in 0..60 {
            m.info(format!("m{i}"));
        }
        assert_eq!(m.len(), MAX_MESSAGES);
        let texts: Vec<&str> = m.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(texts.first().copied(), Some("m10"));
        assert_eq!(texts.last().copied(), Some("m59"));
    }

    #[test]
    fn levels_and_clear() {
        let mut m = Messages::new();
        assert!(m.is_empty());
        m.info("a");
        m.warn("b");
        m.error("c");
        let levels: Vec<Level> = m.iter().map(|x| x.level).collect();
        assert_eq!(levels, vec![Level::Info, Level::Warning, Level::Error]);
        m.clear();
        assert!(m.is_empty());
    }
}
