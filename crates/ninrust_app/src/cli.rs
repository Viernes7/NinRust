//! Command-line parsing (std::env::args).

use std::ffi::OsString;
use std::path::PathBuf;

use crate::config::RegionChoice;
use crate::error::{AppError, AppResult};
use crate::texts;

/// Options of the headless mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlessOptions {
    /// ROM to load.
    pub rom: Option<PathBuf>,
    /// Number of frames to run.
    pub frames: u64,
    /// True when `--frames` was given explicitly.
    pub frames_explicit: bool,
    /// Input replay file.
    pub input: Option<PathBuf>,
    /// Destination of the last frame as PPM.
    pub dump_frame: Option<PathBuf>,
    /// Print the report to stdout.
    pub print_hash: bool,
    /// Destination of the serial output bytes.
    pub serial_out: Option<PathBuf>,
    /// Save state to restore before running.
    pub load_state: Option<PathBuf>,
    /// Destination of the save state written after running.
    pub save_state: Option<PathBuf>,
    /// NES video region (`auto` detects it from the header and file name).
    pub region: RegionChoice,
}

impl Default for HeadlessOptions {
    fn default() -> Self {
        Self {
            rom: None,
            frames: 60,
            frames_explicit: false,
            input: None,
            dump_frame: None,
            print_hash: false,
            serial_out: None,
            load_state: None,
            save_state: None,
            region: RegionChoice::Auto,
        }
    }
}

/// Action requested on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Open the graphical interface, optionally with a ROM.
    Gui {
        /// ROM to open at startup.
        rom: Option<PathBuf>,
    },
    /// Run without a window.
    Headless(HeadlessOptions),
    /// List the ROMs under a folder.
    Inspect(PathBuf),
    /// Show the help.
    Help,
    /// Show the version.
    Version,
}

/// Returns the help text.
pub fn usage() -> String {
    texts::USAGE.to_string()
}

fn usage_err<T>(msg: String) -> AppResult<T> {
    Err(AppError::Usage(msg))
}

fn value(it: &mut std::vec::IntoIter<OsString>, flag: &str) -> AppResult<PathBuf> {
    match it.next() {
        Some(v) => Ok(PathBuf::from(v)),
        None => usage_err(texts::missing_value(flag)),
    }
}

/// Parses the arguments (without the program name).
pub fn parse<I, S>(args: I) -> AppResult<Command>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    let total = args.len();
    let mut it = args.into_iter();
    let mut headless = false;
    let mut opts = HeadlessOptions::default();
    let mut positional: Option<PathBuf> = None;
    let mut inspect: Option<PathBuf> = None;
    let mut headless_flag: Option<&'static str> = None;

    while let Some(arg) = it.next() {
        let text = arg.to_string_lossy().into_owned();
        match text.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--version" | "-V" => return Ok(Command::Version),
            "--inspect" => inspect = Some(value(&mut it, "--inspect")?),
            "--headless" => headless = true,
            "--rom" => {
                if positional.is_some() {
                    return usage_err(texts::TWO_ROMS.into());
                }
                positional = Some(value(&mut it, "--rom")?);
            }
            "--frames" => {
                let raw = value(&mut it, "--frames")?;
                let raw = raw.to_string_lossy().into_owned();
                match raw.parse::<u64>() {
                    Ok(0) => return usage_err(texts::FRAMES_ZERO.into()),
                    Ok(n) => {
                        opts.frames = n;
                        opts.frames_explicit = true;
                    }
                    Err(_) => return usage_err(texts::bad_number("--frames", &raw)),
                }
                headless_flag.get_or_insert("--frames");
            }
            "--input" => {
                opts.input = Some(value(&mut it, "--input")?);
                headless_flag.get_or_insert("--input");
            }
            "--dump-frame" => {
                opts.dump_frame = Some(value(&mut it, "--dump-frame")?);
                headless_flag.get_or_insert("--dump-frame");
            }
            "--print-hash" => {
                opts.print_hash = true;
                headless_flag.get_or_insert("--print-hash");
            }
            "--serial-out" => {
                opts.serial_out = Some(value(&mut it, "--serial-out")?);
                headless_flag.get_or_insert("--serial-out");
            }
            "--load-state" => {
                opts.load_state = Some(value(&mut it, "--load-state")?);
                headless_flag.get_or_insert("--load-state");
            }
            "--save-state" => {
                opts.save_state = Some(value(&mut it, "--save-state")?);
                headless_flag.get_or_insert("--save-state");
            }
            "--region" => {
                let raw = value(&mut it, "--region")?;
                let raw = raw.to_string_lossy().into_owned();
                opts.region = RegionChoice::parse(&raw)
                    .ok_or_else(|| AppError::Usage(texts::bad_region(&raw)))?;
                headless_flag.get_or_insert("--region");
            }
            s if s.starts_with('-') && s.len() > 1 => return usage_err(texts::unknown_flag(s)),
            _ => {
                if positional.is_some() {
                    return usage_err(texts::TWO_ROMS.into());
                }
                positional = Some(PathBuf::from(arg));
            }
        }
    }

    if let Some(dir) = inspect {
        // Only `--inspect <dir>` itself (two arguments) is allowed.
        if total != 2 {
            return usage_err(texts::INSPECT_ALONE.into());
        }
        return Ok(Command::Inspect(dir));
    }
    if headless {
        if opts.input.is_some() && opts.load_state.is_some() {
            return usage_err(texts::INPUT_WITH_LOAD_STATE.into());
        }
        opts.rom = positional;
        return Ok(Command::Headless(opts));
    }
    if let Some(flag) = headless_flag {
        return usage_err(texts::needs_headless(flag));
    }
    Ok(Command::Gui { rom: positional })
}

#[cfg(test)]
mod tests {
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
    fn simple_commands() {
        assert_eq!(p(&["--help"]).unwrap(), Command::Help);
        assert_eq!(p(&["-V"]).unwrap(), Command::Version);
        assert_eq!(
            p(&["--inspect", "d"]).unwrap(),
            Command::Inspect("d".into())
        );
        assert!(usage().contains("--headless"));
    }
}
