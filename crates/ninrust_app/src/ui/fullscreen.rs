//! Fullscreen switching.

use eframe::egui::{Context, ViewportCommand};

use crate::config::Config;

/// Enters or leaves fullscreen and keeps the configuration in sync.
pub fn set(ctx: &Context, config: &mut Config, on: bool) {
    config.video.fullscreen = on;
    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
}

/// Flips the fullscreen state.
pub fn toggle(ctx: &Context, config: &mut Config) {
    let on = !config.video.fullscreen;
    set(ctx, config, on);
}
