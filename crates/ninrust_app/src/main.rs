use std::process::ExitCode;

fn main() -> ExitCode {
    match ninrust_app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("[NinRust] Error: {error}");
            ExitCode::FAILURE
        }
    }
}
