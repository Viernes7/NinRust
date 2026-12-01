//! `[net]` settings for local-network play.

use serde::{Deserialize, Serialize};

/// Smallest allowed input delay in frames.
pub const MIN_INPUT_DELAY: u8 = 2;
/// Largest allowed input delay in frames.
pub const MAX_INPUT_DELAY: u8 = 6;

/// Network settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetConfig {
    /// UDP port used for party discovery.
    pub udp_port: u16,
    /// TCP/UDP port used by a hosted game.
    pub tcp_port: u16,
    /// Input delay in frames (2-6).
    pub input_delay: u8,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self {
            udp_port: 47160,
            tcp_port: 47161,
            input_delay: 3,
        }
    }
}

impl NetConfig {
    /// Clamps the delay into range; returns a warning when it changed.
    pub fn sanitize(&mut self) -> Option<String> {
        let fixed = self.input_delay.clamp(MIN_INPUT_DELAY, MAX_INPUT_DELAY);
        if fixed == self.input_delay {
            return None;
        }
        let msg = format!(
            "net.input_delay {} is out of range ({MIN_INPUT_DELAY}-{MAX_INPUT_DELAY}); using {fixed}.",
            self.input_delay
        );
        self.input_delay = fixed;
        Some(msg)
    }
}
