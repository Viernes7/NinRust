// Release builds on Windows use the GUI subsystem (no console window).
// Debug builds keep the console for development and tests.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    match ninrust_app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("[NinRust] Error: {error}");
            // Without a console the GUI error would be invisible, so show it.
            // CLI and headless modes never open a dialog (it would block scripts).
            if ninrust_app::is_gui_invocation() {
                rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Error)
                    .set_title("NinRust")
                    .set_description(format!("{error}"))
                    .show();
            }
            ExitCode::FAILURE
        }
    }
}
