//! `logsy`: the Logsy desktop application.

use std::process::ExitCode;

fn main() -> ExitCode {
    match logsy_app::ui::run(std::env::args_os().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("logsy: {error}");
            ExitCode::FAILURE
        }
    }
}
