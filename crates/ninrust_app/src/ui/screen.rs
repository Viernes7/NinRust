//! Emulated screen: texture upload and integer-scaled drawing.

use eframe::egui::{self, Color32, ColorImage, Rect, TextureHandle, TextureOptions, Vec2};

use super::pointer;
use crate::emu::EmuHandle;

/// Default frame size used before any frame is known (Game Boy).
pub const DEFAULT_FRAME_SIZE: Vec2 = Vec2::new(160.0, 144.0);

/// Largest integer scale that fits `frame` in `panel` (minimum 1). When the
/// panel is smaller than 1x, returns the fractional scale keeping the aspect.
pub fn fit_scale(panel: Vec2, frame: Vec2) -> f32 {
    if frame.x <= 0.0 || frame.y <= 0.0 || panel.x <= 0.0 || panel.y <= 0.0 {
        return 1.0;
    }
    let ratio = (panel.x / frame.x).min(panel.y / frame.y);
    if ratio >= 1.0 { ratio.floor() } else { ratio }
}

/// Texture holder for the emulated screen.
#[derive(Default)]
pub struct Screen {
    texture: Option<TextureHandle>,
    last_number: Option<u64>,
    last_smooth: bool,
    image_rect: Option<Rect>,
    area_rect: Option<Rect>,
}

impl Screen {
    /// Creates an empty screen.
    pub fn new() -> Self {
        Self::default()
    }

    /// Forces the next [`Screen::update`] to upload (after a system change).
    pub fn invalidate(&mut self) {
        self.last_number = None;
    }

    /// Size of the current frame in pixels.
    pub fn frame_size(&self) -> Vec2 {
        self.texture
            .as_ref()
            .map_or(DEFAULT_FRAME_SIZE, TextureHandle::size_vec2)
    }

    /// Uploads the shared frame when it changed (or the filter changed).
    pub fn update(&mut self, ctx: &egui::Context, emu: &EmuHandle, smooth: bool) {
        let force = self.last_number.is_none() || self.last_smooth != smooth;
        let last = self.last_number;
        let fresh = emu.with_frame(|shared| {
            if !force && last == Some(shared.number) {
                return None;
            }
            let (w, h) = (
                shared.frame.width() as usize,
                shared.frame.height() as usize,
            );
            let image = ColorImage::from_rgba_unmultiplied([w, h], shared.frame.pixels());
            Some((shared.number, image))
        });
        let Some(Some((number, image))) = fresh else {
            return;
        };
        let options = if smooth {
            TextureOptions::LINEAR
        } else {
            TextureOptions::NEAREST
        };
        match self.texture.as_mut() {
            Some(texture) => texture.set(image, options),
            None => self.texture = Some(ctx.load_texture("screen", image, options)),
        }
        self.last_number = Some(number);
        self.last_smooth = smooth;
    }

    /// Loads a black texture of `size` (tests that run the layout without an emulator).
    #[cfg(test)]
    pub(super) fn set_test_texture(&mut self, ctx: &egui::Context, size: [usize; 2]) {
        let image = ColorImage::filled(size, Color32::BLACK);
        self.texture = Some(ctx.load_texture("screen", image, TextureOptions::NEAREST));
    }

    /// Rectangle where the image was drawn last time, if any.
    pub fn image_rect(&self) -> Option<Rect> {
        self.image_rect
    }

    /// Game panel rectangle (image plus black margins) drawn last time.
    pub fn area_rect(&self) -> Option<Rect> {
        self.area_rect
    }

    /// Draws the frame centered on a black background. With `gun` set, the
    /// image captures mouse clicks, hides the system cursor and shows a
    /// crosshair.
    pub fn show(&mut self, ui: &mut egui::Ui, gun: bool) {
        let area = ui.available_rect_before_wrap();
        ui.painter().rect_filled(area, 0.0, Color32::BLACK);
        self.area_rect = Some(area);
        let Some(texture) = &self.texture else {
            self.image_rect = None;
            return;
        };
        let frame = texture.size_vec2();
        let size = frame * fit_scale(area.size(), frame);
        let rect = Rect::from_center_size(area.center(), size);
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
        self.image_rect = Some(rect);
        if gun {
            // Sensing clicks keeps them from reaching any other widget.
            let response = ui.interact(rect, ui.id().with("gun"), egui::Sense::click_and_drag());
            if let (true, Some(pos)) = (response.hovered(), response.hover_pos()) {
                pointer::draw_crosshair(ui.ctx(), ui.painter(), pos);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: Vec2 = Vec2::new(160.0, 144.0);

    #[test]
    fn exact_multiples() {
        assert_eq!(fit_scale(Vec2::new(480.0, 432.0), GB), 3.0);
        assert_eq!(fit_scale(GB, GB), 1.0);
    }

    #[test]
    fn floors_to_integer() {
        assert_eq!(fit_scale(Vec2::new(500.0, 500.0), GB), 3.0);
        assert_eq!(fit_scale(Vec2::new(1000.0, 300.0), GB), 2.0);
    }

    #[test]
    fn smaller_panel_scales_down_keeping_aspect() {
        let s = fit_scale(Vec2::new(80.0, 200.0), GB);
        assert!((s - 0.5).abs() < 1e-6);
        let s = fit_scale(Vec2::new(300.0, 72.0), GB);
        assert!((s - 0.5).abs() < 1e-6);
    }

    #[test]
    fn non_square_frames_and_degenerate_input() {
        let nes = Vec2::new(256.0, 240.0);
        assert_eq!(fit_scale(Vec2::new(1024.0, 700.0), nes), 2.0);
        assert_eq!(fit_scale(Vec2::ZERO, GB), 1.0);
        assert_eq!(fit_scale(GB, Vec2::ZERO), 1.0);
    }
}
