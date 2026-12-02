use super::*;

fn p(args: &[&str]) -> AppResult<Command> {
    parse(args.iter().copied())
}

fn is_usage(r: AppResult<Command>) -> bool {
    matches!(r, Err(AppError::Usage(_)))
}

#[test]
fn gui_variants() {
    assert_eq!(p(&[]).unwrap(), Command::Gui { rom: None });
    assert_eq!(
        p(&["a.gb"]).unwrap(),
        Command::Gui {
            rom: Some("a.gb".into())
        }
    );
}

#[test]
fn headless_options() {
    let c = p(&["--headless", "--frames", "10", "--print-hash"]).unwrap();
    let expected = HeadlessOptions {
        frames: 10,
        frames_explicit: true,
        print_hash: true,
        ..HeadlessOptions::default()
    };
    assert_eq!(c, Command::Headless(expected));
}

#[test]
fn state_flags() {
    let c = p(&["--headless", "--load-state", "a.st", "--save-state", "b.st"]).unwrap();
    let expected = HeadlessOptions {
        load_state: Some("a.st".into()),
        save_state: Some("b.st".into()),
        ..HeadlessOptions::default()
    };
    assert_eq!(c, Command::Headless(expected));
    assert!(is_usage(p(&["--load-state", "a.st"])));
    assert!(is_usage(p(&["--save-state", "a.st"])));
    assert!(is_usage(p(&["--headless", "--save-state"])));
}

#[test]
fn region_flag() {
    let Command::Headless(o) = p(&["--headless", "--region", "PAL"]).unwrap() else {
        panic!("headless expected");
    };
    assert_eq!(o.region, RegionChoice::Pal);
    assert!(is_usage(p(&["--headless", "--region", "secam"])));
    assert!(is_usage(p(&["--region", "pal"])));
    assert!(is_usage(p(&["--headless", "--region"])));
}

#[test]
fn input_flag_keeps_frames_implicit() {
    let Command::Headless(o) = p(&["--headless", "--input", "r.nrr"]).unwrap() else {
        panic!("headless expected");
    };
    assert!(!o.frames_explicit && o.input.is_some());
}

#[test]
fn usage_errors() {
    assert!(is_usage(p(&["--headless", "--frames", "0"])));
    assert!(is_usage(p(&[
        "--headless",
        "--input",
        "a",
        "--load-state",
        "b"
    ])));
    assert!(is_usage(p(&[
        "--headless",
        "--load-state",
        "b",
        "--input",
        "a"
    ])));
    assert!(is_usage(p(&["--headless", "--frames", "abc"])));
    assert!(is_usage(p(&["--headless", "--frames"])));
    assert!(is_usage(p(&["--bogus"])));
    assert!(is_usage(p(&["--print-hash"])));
    assert!(is_usage(p(&["a.gb", "b.gb"])));
    assert!(is_usage(p(&["--inspect"])));
    assert!(is_usage(p(&["--inspect", "d", "--headless"])));
}

#[test]
fn dump_at_and_press_start() {
    let c = p(&[
        "--headless",
        "--dump-at",
        "900,300,300",
        "--dump-dir",
        "d",
        "--press-start",
        "180",
    ])
    .unwrap();
    let Command::Headless(o) = c else {
        panic!("headless expected");
    };
    assert_eq!(o.dump_at, vec![300, 900]);
    assert_eq!(o.frames, 900);
    assert!(!o.frames_explicit);
    assert_eq!(o.press_start, Some(180));
    let Command::Headless(o) = p(&[
        "--headless",
        "--dump-at",
        "5",
        "--dump-dir",
        "d",
        "--frames",
        "7",
    ])
    .unwrap() else {
        panic!("headless expected");
    };
    assert_eq!(o.frames, 7);
}

#[test]
fn dump_and_press_start_errors() {
    assert!(is_usage(p(&[
        "--headless",
        "--dump-at",
        "1,x",
        "--dump-dir",
        "d"
    ])));
    assert!(is_usage(p(&[
        "--headless",
        "--dump-at",
        "0",
        "--dump-dir",
        "d"
    ])));
    assert!(is_usage(p(&["--headless", "--dump-at", "5"])));
    assert!(is_usage(p(&["--headless", "--dump-dir", "d"])));
    assert!(is_usage(p(&["--headless", "--press-start", "0"])));
    assert!(is_usage(p(&["--press-start", "10"])));
    assert!(is_usage(p(&[
        "--headless",
        "--press-start",
        "10",
        "--input",
        "r"
    ])));
    assert!(is_usage(p(&[
        "--headless",
        "--input",
        "r",
        "--press-start",
        "10"
    ])));
}

#[test]
fn simple_commands() {
    assert_eq!(p(&["--help"]).unwrap(), Command::Help);
    assert_eq!(p(&["-V"]).unwrap(), Command::Version);
    assert_eq!(
        p(&["--inspect", "d"]).unwrap(),
        Command::Inspect("d".into())
    );
    assert!(usage().contains("--headless"));
}
