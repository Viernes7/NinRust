use super::*;

fn state(buttons: &[Button]) -> InputState {
    let mut s = InputState::new();
    for &b in buttons {
        s.press(0, b);
    }
    s
}

#[test]
fn single_directions_pass_through() {
    let mut f = OpposingFilter::new();
    for b in [Button::Left, Button::Right, Button::Up, Button::Down] {
        assert_eq!(f.apply(state(&[b])), state(&[b]));
        assert_eq!(f.apply(InputState::new()), InputState::new());
    }
}

#[test]
fn last_pressed_wins_and_previous_resumes() {
    let mut f = OpposingFilter::new();
    assert_eq!(f.apply(state(&[Button::Right])), state(&[Button::Right]));
    let both = state(&[Button::Right, Button::Left]);
    assert_eq!(f.apply(both), state(&[Button::Left]));
    assert_eq!(f.apply(both), state(&[Button::Left]));
    assert_eq!(f.apply(state(&[Button::Right])), state(&[Button::Right]));
}

#[test]
fn left_first_then_right_gives_right() {
    let mut f = OpposingFilter::new();
    f.apply(state(&[Button::Left]));
    assert_eq!(
        f.apply(state(&[Button::Left, Button::Right])),
        state(&[Button::Right])
    );
}

#[test]
fn same_frame_press_releases_both() {
    let mut f = OpposingFilter::new();
    let both = state(&[Button::Left, Button::Right]);
    assert_eq!(f.apply(both), InputState::new());
    assert_eq!(f.apply(both), InputState::new());
    assert_eq!(f.apply(state(&[Button::Left])), state(&[Button::Left]));
}

#[test]
fn axes_are_independent() {
    let mut f = OpposingFilter::new();
    f.apply(state(&[Button::Right, Button::Up]));
    let out = f.apply(state(&[Button::Right, Button::Left, Button::Up]));
    assert_eq!(out, state(&[Button::Left, Button::Up]));
    let out = f.apply(state(&[Button::Left, Button::Up, Button::Down]));
    assert_eq!(out, state(&[Button::Left, Button::Down]));
}

#[test]
fn other_buttons_are_untouched() {
    let mut f = OpposingFilter::new();
    let raw = state(&[
        Button::Left,
        Button::Right,
        Button::A,
        Button::B,
        Button::Start,
        Button::Select,
    ]);
    let out = f.apply(raw);
    assert_eq!(
        out,
        state(&[Button::A, Button::B, Button::Start, Button::Select])
    );
}

#[test]
fn players_are_independent() {
    let mut f = OpposingFilter::new();
    let mut raw = InputState::new();
    raw.press(0, Button::Right);
    raw.press(1, Button::Left);
    f.apply(raw);
    raw.press(0, Button::Left);
    raw.press(1, Button::Right);
    let out = f.apply(raw);
    assert!(out.is_pressed(0, Button::Left) && !out.is_pressed(0, Button::Right));
    assert!(out.is_pressed(1, Button::Right) && !out.is_pressed(1, Button::Left));
}

#[test]
fn reset_forgets_memory() {
    let mut f = OpposingFilter::new();
    f.apply(state(&[Button::Right]));
    f.reset();
    // After a reset both held at once count as pressed in the same call.
    assert_eq!(
        f.apply(state(&[Button::Right, Button::Left])),
        InputState::new()
    );
}
