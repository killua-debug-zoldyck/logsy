//! Command-line entry point for the synthetic log generator. Run with no
//! arguments for usage.
//!
//! Exit codes: 0 on success, 1 if generation fails, 2 for invalid arguments
//! or configuration.

mod cli_args;

use std::process::ExitCode;

use cli_args::{Command, USAGE};
use log_gen::{GenerateError, GenerationSummary, write_file, write_scenario};

fn main() -> ExitCode {
    let command = match cli_args::parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("error: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = match command {
        Command::File { path, config } => write_file(&config, &path).map(Some),
        Command::Scenario { kind, dir, config } => {
            write_scenario(kind, &config, &dir).map(|()| None)
        }
    };
    match result {
        Ok(summary) => {
            if let Some(summary) = summary {
                print_summary(&summary);
            }
            ExitCode::SUCCESS
        }
        Err(error @ (GenerateError::Config(_) | GenerateError::ZeroRotatedFiles)) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}

fn print_summary(summary: &GenerationSummary) {
    println!("bytes={}", summary.bytes);
    println!("records={}", summary.records);
    println!("physical_lines={}", summary.physical_lines);
    println!("malformed_records={}", summary.malformed_records);
    println!("out_of_order_records={}", summary.out_of_order_records);
    println!("last_timestamp_unix_ms={}", summary.last_timestamp_unix_ms);
}
