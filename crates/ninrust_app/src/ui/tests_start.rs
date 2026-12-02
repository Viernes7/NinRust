use eframe::egui::{self, RawInput, Rect, pos2, vec2};

use super::messages::Messages;
use super::session::Session;
use super::start::StartScreen;
use super::start_card::{
    CARD_GAP, CARD_HEIGHT, CARD_WIDTH, GridLayout, card_offset, fit_size, grid_height, grid_layout,
    grid_rows, relative_date,
};
use crate::config::Config;
use crate::storage::paths::AppPaths;

#[test]
fn relative_dates() {
    let day = 86_400;
    assert_eq!(relative_date(1000, 900), "Today");
    assert_eq!(relative_date(2 * day, day - 1), "Yesterday");
    assert_eq!(relative_date(10 * day, 7 * day), "3 days ago");
    assert_eq!(relative_date(5, 100), "Today");
}

fn temp_paths(tag: &str) -> AppPaths {
    let dir = std::env::temp_dir().join(format!("ninrust_start_{tag}_{}", std::process::id()));
    let paths = AppPaths::with_root(dir);
    let _ = paths.ensure_dirs();
    paths
}

fn find_rom() -> Option<std::path::PathBuf> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test_roms/nes");
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "nes"))
}

#[test]
fn session_registers_and_removes_recent() {
    let Some(rom) = find_rom() else { return };
    let paths = temp_paths("reg");
    let root = paths.root().to_path_buf();
    let mut msgs = Messages::new();
    let mut s = Session::new(paths, Config::default(), &mut msgs);
    assert!(!s.has_rom());
    assert!(s.open_rom(&rom, &mut msgs));
    assert_eq!(s.recent().entries().len(), 1);
    let reloaded = crate::recent::RecentList::load(&s.paths);
    assert_eq!(reloaded.entries().len(), 1);
    s.remove_recent(&rom, &mut msgs);
    assert!(s.recent().entries().is_empty());
    assert!(rom.is_file());
    s.shutdown();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn grid_layout_columns_and_margin() {
    let (w, gap) = (CARD_WIDTH, CARD_GAP);
    // Narrower than one card: still one column, no negative margin.
    assert_eq!(
        grid_layout(50.0, 5),
        GridLayout {
            columns: 1,
            margin: 0.0
        }
    );
    // One game in a wide window: one column, centred.
    let one = grid_layout(900.0, 1);
    assert_eq!(one.columns, 1);
    assert!((one.margin - (900.0 - w) / 2.0).abs() < 1e-3);
    // Exactly three cards fit.
    let three = 3.0 * w + 2.0 * gap;
    assert_eq!(grid_layout(three, 8).columns, 3);
    assert_eq!(grid_layout(three - 1.0, 8).columns, 2);
    assert_eq!(grid_layout(three, 8).margin, 0.0);
    // Never more columns than cards, and the used block is centred.
    let l = grid_layout(1500.0, 3);
    assert_eq!(l.columns, 3);
    assert!((2.0 * l.margin + three - 1500.0).abs() < 1e-3);
    assert_eq!(grid_layout(1500.0, 0).columns, 1);
}

#[test]
fn grid_offsets_and_height() {
    let l = GridLayout {
        columns: 3,
        margin: 10.0,
    };
    assert_eq!(grid_rows(l, 8), 3);
    assert_eq!(grid_rows(l, 0), 0);
    assert_eq!(card_offset(l, 0), vec2(10.0, 0.0));
    assert_eq!(
        card_offset(l, 2),
        vec2(10.0 + 2.0 * (CARD_WIDTH + CARD_GAP), 0.0)
    );
    assert_eq!(card_offset(l, 3), vec2(10.0, CARD_HEIGHT + CARD_GAP));
    assert_eq!(grid_height(0), 0.0);
    assert_eq!(grid_height(2), 2.0 * CARD_HEIGHT + CARD_GAP);
}

#[test]
fn fit_size_keeps_aspect() {
    let fitted = fit_size(vec2(256.0, 240.0), vec2(156.0, 112.0));
    assert!(fitted.x <= 156.0 + 1e-3 && fitted.y <= 112.0 + 1e-3);
    assert!((fitted.x / fitted.y - 256.0 / 240.0).abs() < 1e-3);
    assert_eq!(fit_size(vec2(0.0, 10.0), vec2(5.0, 6.0)), vec2(5.0, 6.0));
}

/// Writes a recent list with `count` entries (the last one points at a missing
/// file) and returns a session that loaded it plus the temp root.
fn session_with_games(tag: &str, count: usize) -> (Session, std::path::PathBuf) {
    let paths = temp_paths(tag);
    let root = paths.root().to_path_buf();
    let mut text = String::new();
    for i in 0..count {
        let file = root.join(format!("game_{i}.nes"));
        if i + 1 < count {
            let _ = std::fs::write(&file, b"x");
        }
        let title = if i % 2 == 0 {
            "A very long game title that needs more than one line to show".to_string()
        } else {
            format!("Game {i}")
        };
        text.push_str(&format!(
            "[[games]]\npath = '{}'\nsystem = 'nes'\ntitle = '{title}'\nlast_played = {i}\ncrc32 = {i}\n\n",
            file.display()
        ));
    }
    let _ = std::fs::write(paths.recent_file(), text);
    let mut msgs = Messages::new();
    let session = Session::new(paths, Config::default(), &mut msgs);
    (session, root)
}

fn draw(ctx: &egui::Context, screen: &mut StartScreen, s: &mut Session, width: f32) {
    // Two passes: the first one lets egui settle sizes.
    for _ in 0..2 {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 700.0))),
            ..RawInput::default()
        };
        let _ = ctx.run(raw, |ctx| {
            let _ = screen.show(ctx, s);
        });
    }
}

#[test]
fn cards_are_aligned_and_centred() {
    for (count, width) in [
        (1usize, 960.0f32),
        (3, 960.0),
        (8, 960.0),
        (8, 500.0),
        (8, 1600.0),
    ] {
        let (mut session, root) = session_with_games(&format!("grid{count}_{width}"), count);
        assert_eq!(session.recent().entries().len(), count);
        let ctx = egui::Context::default();
        let mut screen = StartScreen::new();
        draw(&ctx, &mut screen, &mut session, width);
        let rects = screen.card_rects().to_vec();
        assert_eq!(rects.len(), count);
        let columns = grid_layout(width - 16.0, count).columns;
        for (i, r) in rects.iter().enumerate() {
            assert_eq!(r.size(), vec2(CARD_WIDTH, CARD_HEIGHT));
            // Same row -> same top; cards of a row follow each other.
            let first = rects[i - i % columns];
            assert_eq!(r.top(), first.top(), "count {count} width {width} card {i}");
            if i % columns > 0 {
                assert!((r.left() - rects[i - 1].right() - CARD_GAP).abs() < 1e-3);
            }
        }
        // First row is centred in the window.
        let used = columns.min(count);
        let row_left = rects[0].left();
        let row_right = rects[used - 1].right();
        let centre = (row_left + row_right) / 2.0;
        assert!(
            (centre - width / 2.0).abs() < 1.5 || columns == 1 && width < 200.0,
            "count {count} width {width}: centre {centre}"
        );
        session.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }
}
