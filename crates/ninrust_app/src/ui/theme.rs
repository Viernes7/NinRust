//! Dark theme and palette.

use eframe::egui::{Color32, Context, Stroke, Visuals};

/// Window background.
pub const BACKGROUND: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x24);
/// Panels and windows.
pub const PANEL: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x33);
/// Primary text.
pub const TEXT: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF2);
/// Secondary text.
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xA0, 0xA0, 0xAA);
/// Accent color.
pub const ACCENT: Color32 = Color32::from_rgb(0xE4, 0x57, 0x2E);
/// Borders.
pub const BORDER: Color32 = Color32::from_rgb(0x55, 0x55, 0x5F);
/// Error color.
pub const ERROR: Color32 = Color32::from_rgb(0xD7, 0x26, 0x3D);
/// Success color.
pub const SUCCESS: Color32 = Color32::from_rgb(0x3B, 0xB2, 0x73);

/// Builds the application visuals.
pub fn visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BACKGROUND;
    v.faint_bg_color = BACKGROUND;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.hyperlink_color = ACCENT;
    v.error_fg_color = ERROR;
    v.warn_fg_color = ACCENT;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.inactive.bg_fill = BACKGROUND;
    v.widgets.inactive.weak_bg_fill = BACKGROUND;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    v
}

/// Installs the theme into the egui context.
pub fn apply(ctx: &Context) {
    ctx.set_visuals(visuals());
}
