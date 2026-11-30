//! Mouse as a light gun: window position to image pixel, and the crosshair.

use eframe::egui::{self, Color32, CursorIcon, Order, Painter, Pos2, Rect, Stroke, Vec2};
use ninrust_core::PointerState;

/// Raw mouse data for one frame, already read from egui.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MouseSample {
    /// Pointer position in window points, if known.
    pub pos: Option<Pos2>,
    /// Left button held.
    pub left: bool,
    /// Right button held.
    pub right: bool,
    /// Window has focus.
    pub focused: bool,
    /// The pointer is over the bare background (no menu, popup or window).
    pub over_background: bool,
}

/// Converts a window position into image pixel coordinates. `rect` is where
/// the image is drawn and `frame` its size in image pixels. Returns `None`
/// outside the rectangle (the right and bottom edges are exclusive).
pub fn image_pixel(pos: Pos2, rect: Rect, frame: Vec2) -> Option<(u16, u16)> {
    if rect.width() <= 0.0 || rect.height() <= 0.0 || frame.x < 1.0 || frame.y < 1.0 {
        return None;
    }
    let inside = pos.x >= rect.min.x && pos.x < rect.max.x && pos.y >= rect.min.y;
    if !inside || pos.y >= rect.max.y {
        return None;
    }
    let fx = (pos.x - rect.min.x) / rect.width() * frame.x;
    let fy = (pos.y - rect.min.y) / rect.height() * frame.y;
    // Truncation is the intent: floor of a non-negative value, then clamped.
    let x = (fx as u32).min(frame.x as u32 - 1);
    let y = (fy as u32).min(frame.y as u32 - 1);
    Some((
        u16::try_from(x).unwrap_or(u16::MAX),
        u16::try_from(y).unwrap_or(u16::MAX),
    ))
}

/// Builds the pointer state: left button = trigger, right button = start.
/// Any other system than Mega Drive, no image or no focus gives the default.
pub fn pointer_state(
    mega_drive: bool,
    sample: MouseSample,
    image: Option<Rect>,
    frame: Vec2,
) -> PointerState {
    let (true, Some(rect), Some(pos), true) = (mega_drive, image, sample.pos, sample.focused)
    else {
        return PointerState::default();
    };
    let Some((x, y)) = image_pixel(pos, rect, frame).filter(|_| sample.over_background) else {
        return PointerState::default();
    };
    PointerState {
        x,
        y,
        on_screen: true,
        trigger: sample.left,
        start: sample.right,
    }
}

/// Reads the mouse from egui.
pub fn sample(ctx: &egui::Context) -> MouseSample {
    let (pos, left, right, focused) = ctx.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.button_down(egui::PointerButton::Primary),
            i.pointer.button_down(egui::PointerButton::Secondary),
            i.focused,
        )
    });
    let over_background = pos.is_some_and(|p| {
        ctx.layer_id_at(p)
            .is_none_or(|layer| layer.order == Order::Background)
    });
    MouseSample {
        pos,
        left,
        right,
        focused,
        over_background,
    }
}

/// Hides the system cursor and draws a two-colour cross at `pos`.
pub fn draw_crosshair(ctx: &egui::Context, painter: &Painter, pos: Pos2) {
    ctx.set_cursor_icon(CursorIcon::None);
    let arm = 8.0;
    let gap = 2.0;
    let outer = Stroke::new(3.0_f32, Color32::BLACK);
    let inner = Stroke::new(1.0_f32, Color32::from_rgb(255, 60, 60));
    for stroke in [outer, inner] {
        for dir in [Vec2::X, Vec2::Y] {
            painter.line_segment([pos - dir * arm, pos - dir * gap], stroke);
            painter.line_segment([pos + dir * gap, pos + dir * arm], stroke);
        }
    }
}
