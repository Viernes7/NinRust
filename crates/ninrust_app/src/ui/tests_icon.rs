use super::icon::window_icon;

#[test]
fn icon_is_256_square_rgba() {
    let icon = window_icon().expect("embedded icon must decode");
    assert_eq!((icon.width, icon.height), (256, 256));
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
}

#[test]
fn icon_has_transparent_corners_and_opaque_center() {
    let icon = window_icon().expect("embedded icon must decode");
    let alpha = |x: usize, y: usize| icon.rgba[(y * 256 + x) * 4 + 3];
    assert_eq!(alpha(0, 0), 0);
    assert_eq!(alpha(255, 255), 0);
    assert_eq!(alpha(128, 128), 255);
}
