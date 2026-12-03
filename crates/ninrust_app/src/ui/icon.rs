//! Window icon loaded from the embedded PNG asset.

use eframe::egui::IconData;

/// Returns the window icon, or `None` if the embedded PNG cannot be decoded.
pub fn window_icon() -> Option<IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../../assets/ninrust_256.png")).ok()
}
