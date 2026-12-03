//! Runs the same panels as the application through egui with synthetic mouse
//! events, to prove the mouse reaches the light gun state.

use eframe::egui::{self, Event, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};
use ninrust_core::PointerState;

use super::menu_bar;
use super::messages::Messages;
use super::pointer;
use super::replay_ui::ReplayFlags;
use super::screen::Screen;
use crate::config::Config;

/// Window size used by every test. The width is deliberately not a multiple of
/// the integer-scaled image width (3 x 320 = 960 in a ~676 px tall area), so
/// black margins always exist at the left and right of the image.
const WINDOW: egui::Vec2 = vec2(1200.0, 700.0);

/// One frame of the application layout; returns the pointer state it computes.
fn pass(
    ctx: &egui::Context,
    screen: &mut Screen,
    messages: &mut Messages,
    events: Vec<Event>,
    focused: bool,
) -> PointerState {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), WINDOW)),
        focused,
        events,
        ..RawInput::default()
    };
    let mut out = PointerState::default();
    let _ = ctx.run(raw, |ctx| {
        let _ = menu_bar::show(
            ctx,
            &Config::default(),
            false,
            0,
            true,
            ReplayFlags::default(),
            None,
        );
        messages.show(ctx);
        let frame = egui::Frame::NONE.fill(egui::Color32::BLACK);
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            screen.show(ui, true);
        });
        out = pointer::pointer_state(
            true,
            pointer::sample(ctx),
            screen.image_rect(),
            screen.area_rect(),
            screen.frame_size(),
        );
    });
    out
}

fn button(pos: egui::Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// `with_messages` shows an overlay message, which must not affect the layout.
fn setup(with_messages: bool) -> (egui::Context, Screen, Messages) {
    let ctx = egui::Context::default();
    let mut screen = Screen::new();
    screen.set_test_texture(&ctx, [320, 224]);
    let mut messages = Messages::new();
    if with_messages {
        messages.info("ROM loaded");
    }
    (ctx, screen, messages)
}

/// Settles the layout, then moves the mouse to the image centre.
fn aim_at_centre(
    ctx: &egui::Context,
    screen: &mut Screen,
    messages: &mut Messages,
) -> (egui::Pos2, PointerState) {
    for _ in 0..3 {
        pass(ctx, screen, messages, vec![], true);
    }
    let rect = screen.image_rect().expect("image drawn");
    let centre = rect.center();
    pass(
        ctx,
        screen,
        messages,
        vec![Event::PointerMoved(centre)],
        true,
    );
    let state = pass(ctx, screen, messages, vec![], true);
    (centre, state)
}

#[test]
fn mouse_over_the_image_is_on_screen_without_messages() {
    let (ctx, mut screen, mut messages) = setup(false);
    let (_, state) = aim_at_centre(&ctx, &mut screen, &mut messages);
    assert!(state.on_screen, "pointer not on screen: {state:?}");
    assert_eq!((state.x, state.y), (160, 112));
}

#[test]
fn mouse_over_the_image_is_on_screen_with_overlay_messages() {
    let (ctx, mut screen, mut messages) = setup(true);
    let (_, state) = aim_at_centre(&ctx, &mut screen, &mut messages);
    assert!(state.on_screen, "pointer not on screen: {state:?}");
    assert_eq!((state.x, state.y), (160, 112));
}

#[test]
fn overlay_messages_do_not_change_the_image_area() {
    let (ctx_a, mut screen_a, mut messages_a) = setup(false);
    let (ctx_b, mut screen_b, mut messages_b) = setup(true);
    aim_at_centre(&ctx_a, &mut screen_a, &mut messages_a);
    aim_at_centre(&ctx_b, &mut screen_b, &mut messages_b);
    assert_eq!(screen_a.image_rect(), screen_b.image_rect());
    assert_eq!(screen_a.area_rect(), screen_b.area_rect());
}

#[test]
fn buttons_map_to_trigger_and_start_through_egui() {
    let (ctx, mut screen, mut messages) = setup(true);
    let (centre, _) = aim_at_centre(&ctx, &mut screen, &mut messages);
    let down = vec![button(centre, PointerButton::Primary, true)];
    let state = pass(&ctx, &mut screen, &mut messages, down, true);
    assert!(
        state.on_screen && state.trigger && !state.start,
        "{state:?}"
    );
    let up = vec![button(centre, PointerButton::Primary, false)];
    let state = pass(&ctx, &mut screen, &mut messages, up, true);
    assert!(state.on_screen && !state.trigger, "{state:?}");
    let down = vec![button(centre, PointerButton::Secondary, true)];
    let state = pass(&ctx, &mut screen, &mut messages, down, true);
    assert!(
        state.on_screen && state.start && !state.trigger,
        "{state:?}"
    );
}

#[test]
fn aim_follows_the_mouse_while_a_button_is_held() {
    let (ctx, mut screen, mut messages) = setup(true);
    let (centre, _) = aim_at_centre(&ctx, &mut screen, &mut messages);
    let down = vec![button(centre, PointerButton::Primary, true)];
    pass(&ctx, &mut screen, &mut messages, down, true);
    let rect = screen.image_rect().expect("image drawn");
    let target = rect.min + vec2(rect.width() * 0.25, rect.height() * 0.75);
    let moved = vec![Event::PointerMoved(target)];
    let state = pass(&ctx, &mut screen, &mut messages, moved, true);
    assert!(state.on_screen && state.trigger, "{state:?}");
    assert_eq!((state.x, state.y), (80, 168));
}

#[test]
fn unfocused_window_gives_no_pointer() {
    let (ctx, mut screen, mut messages) = setup(false);
    for _ in 0..3 {
        pass(&ctx, &mut screen, &mut messages, vec![], true);
    }
    let centre = screen.image_rect().expect("image drawn").center();
    let moved = vec![Event::PointerMoved(centre)];
    let state = pass(&ctx, &mut screen, &mut messages, moved, false);
    assert_eq!(state, PointerState::default());
}

#[test]
fn middle_click_over_the_image_is_an_off_screen_shot() {
    let (ctx, mut screen, mut messages) = setup(true);
    let (centre, _) = aim_at_centre(&ctx, &mut screen, &mut messages);
    let down = vec![button(centre, PointerButton::Middle, true)];
    let state = pass(&ctx, &mut screen, &mut messages, down, true);
    assert!(!state.on_screen && state.trigger, "{state:?}");
}

#[test]
fn left_click_on_the_margin_is_an_off_screen_shot() {
    let (ctx, mut screen, mut messages) = setup(true);
    aim_at_centre(&ctx, &mut screen, &mut messages);
    let rect = screen.image_rect().expect("image drawn");
    let area = screen.area_rect().expect("area drawn");
    let pos = pos2(area.min.x + 1.0, rect.center().y);
    assert!(!rect.contains(pos) && area.contains(pos));
    pass(
        &ctx,
        &mut screen,
        &mut messages,
        vec![Event::PointerMoved(pos)],
        true,
    );
    let down = vec![button(pos, PointerButton::Primary, true)];
    let state = pass(&ctx, &mut screen, &mut messages, down, true);
    assert!(!state.on_screen && state.trigger, "{state:?}");
}

#[test]
fn left_click_on_the_menu_bar_does_not_fire() {
    let (ctx, mut screen, mut messages) = setup(true);
    aim_at_centre(&ctx, &mut screen, &mut messages);
    let pos = pos2(300.0, 2.0);
    pass(
        &ctx,
        &mut screen,
        &mut messages,
        vec![Event::PointerMoved(pos)],
        true,
    );
    let down = vec![button(pos, PointerButton::Primary, true)];
    let state = pass(&ctx, &mut screen, &mut messages, down, true);
    assert!(!state.trigger, "{state:?}");
}
