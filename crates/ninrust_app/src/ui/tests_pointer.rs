use eframe::egui::{Rect, Vec2, pos2, vec2};

use super::pointer::{MouseSample, image_pixel, pointer_state};

const FRAME: Vec2 = vec2(320.0, 224.0);

/// Game panel around the test image.
const AREA: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 300.0));

fn rect_at(min: (f32, f32), scale: f32) -> Rect {
    Rect::from_min_size(pos2(min.0, min.1), FRAME * scale)
}

fn sample(x: f32, y: f32) -> MouseSample {
    MouseSample {
        pos: Some(pos2(x, y)),
        left: false,
        right: false,
        middle: false,
        focused: true,
        over_background: true,
    }
}

#[test]
fn corners_and_center_at_each_scale() {
    for scale in [1.0_f32, 2.0, 3.0] {
        let r = rect_at((0.0, 0.0), scale);
        assert_eq!(image_pixel(pos2(0.0, 0.0), r, FRAME), Some((0, 0)));
        let (w, h) = (320.0 * scale, 224.0 * scale);
        assert_eq!(
            image_pixel(pos2(w - 0.01, h - 0.01), r, FRAME),
            Some((319, 223))
        );
        assert_eq!(
            image_pixel(pos2(w / 2.0, h / 2.0), r, FRAME),
            Some((160, 112))
        );
    }
}

#[test]
fn letterbox_offset_and_outside() {
    let r = rect_at((100.0, 40.0), 2.0);
    assert_eq!(image_pixel(pos2(100.0, 40.0), r, FRAME), Some((0, 0)));
    assert_eq!(image_pixel(pos2(103.0, 43.0), r, FRAME), Some((1, 1)));
    assert_eq!(image_pixel(pos2(99.9, 100.0), r, FRAME), None);
    assert_eq!(image_pixel(pos2(200.0, 39.9), r, FRAME), None);
    assert_eq!(image_pixel(pos2(740.0, 100.0), r, FRAME), None);
    assert_eq!(image_pixel(pos2(200.0, 488.0), r, FRAME), None);
}

#[test]
fn degenerate_rect_is_none() {
    let r = Rect::from_min_size(pos2(0.0, 0.0), Vec2::ZERO);
    assert_eq!(image_pixel(pos2(0.0, 0.0), r, FRAME), None);
}

#[test]
fn buttons_map_to_trigger_and_start() {
    let r = rect_at((10.0, 10.0), 1.0);
    let mut s = sample(20.0, 30.0);
    s.left = true;
    let p = pointer_state(true, s, Some(r), Some(AREA), FRAME);
    assert!(p.on_screen && p.trigger && !p.start);
    assert_eq!((p.x, p.y), (10, 20));
    s.left = false;
    s.right = true;
    let p = pointer_state(true, s, Some(r), Some(AREA), FRAME);
    assert!(p.on_screen && !p.trigger && p.start);
}

#[test]
fn off_screen_unfocused_covered_or_other_system_is_default() {
    let r = rect_at((10.0, 10.0), 1.0);
    let mut s = sample(20.0, 30.0);
    s.left = true;
    assert_eq!(
        pointer_state(false, s, Some(r), Some(AREA), FRAME),
        Default::default()
    );
    assert_eq!(
        pointer_state(true, s, None, Some(AREA), FRAME),
        Default::default()
    );
    let out = MouseSample {
        pos: Some(pos2(500.0, 0.0)),
        ..s
    };
    assert_eq!(
        pointer_state(true, out, Some(r), Some(AREA), FRAME),
        Default::default()
    );
    let no_pos = MouseSample { pos: None, ..s };
    assert_eq!(
        pointer_state(true, no_pos, Some(r), Some(AREA), FRAME),
        Default::default()
    );
    let blurred = MouseSample {
        focused: false,
        ..s
    };
    assert_eq!(
        pointer_state(true, blurred, Some(r), Some(AREA), FRAME),
        Default::default()
    );
    let covered = MouseSample {
        over_background: false,
        ..s
    };
    assert_eq!(
        pointer_state(true, covered, Some(r), Some(AREA), FRAME),
        Default::default()
    );
}

#[test]
fn middle_button_over_the_image_is_off_screen_trigger() {
    let r = rect_at((10.0, 10.0), 1.0);
    let mut s = sample(20.0, 30.0);
    s.middle = true;
    let p = pointer_state(true, s, Some(r), Some(AREA), FRAME);
    assert!(!p.on_screen && p.trigger && !p.start);
}

#[test]
fn left_click_on_margins_is_off_screen_trigger() {
    let r = rect_at((10.0, 10.0), 1.0);
    let mut s = sample(2.0, 2.0);
    s.left = true;
    let p = pointer_state(true, s, Some(r), Some(AREA), FRAME);
    assert!(!p.on_screen && p.trigger && !p.start);
    assert_eq!((p.x, p.y), (0, 0));
    s.left = false;
    let p = pointer_state(true, s, Some(r), Some(AREA), FRAME);
    assert!(!p.on_screen && !p.trigger);
}

#[test]
fn right_click_on_margins_is_start_off_screen() {
    let r = rect_at((10.0, 10.0), 1.0);
    let mut s = sample(2.0, 2.0);
    s.right = true;
    let p = pointer_state(true, s, Some(r), Some(AREA), FRAME);
    assert!(!p.on_screen && p.start && !p.trigger);
}
