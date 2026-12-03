//! NinRust desktop frontend: command line, configuration, ROM loading,
//! emulation thread, audio, input and user interface.

pub mod audio;
pub mod cli;
pub mod config;
pub mod emu;
pub mod error;
pub mod headless;
pub mod input;
pub mod inspect;
pub mod logging;
pub mod net;
pub mod recent;
pub mod rom;
pub mod storage;
pub mod texts;
pub mod ui;

pub use error::{AppError, AppResult};

/// Entry point called by `main.rs`; parses the command line and dispatches.
pub fn run() -> AppResult<()> {
    match cli::parse(std::env::args_os().skip(1))? {
        cli::Command::Help => println!("{}", cli::usage()),
        cli::Command::Version => println!("{} {}", texts::APP_NAME, texts::APP_VERSION),
        cli::Command::Inspect(dir) => inspect::run(&dir)?,
        cli::Command::Headless(opts) => {
            let report = headless::run(&opts)?;
            if opts.print_hash {
                println!("{}", headless::format_report(&report));
            }
        }
        cli::Command::Gui { rom } => ui::run_gui(rom)?,
    }
    Ok(())
}

/// Returns true when the command line selects the graphical interface
/// (not help, version, inspect, headless, or an invalid command line).
pub fn is_gui_invocation() -> bool {
    matches!(
        cli::parse(std::env::args_os().skip(1)),
        Ok(cli::Command::Gui { .. })
    )
}
