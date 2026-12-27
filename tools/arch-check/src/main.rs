//! Command-line entry point: `arch-check <allowlist-path>`.
//!
//! Runs `cargo metadata` for the Windows x64 target, checks the result against
//! the allowlist and exits with 0 when the graph is allowed, 1 on violations
//! and 2 when the check could not run.

use std::env;
use std::fs;
use std::process::{Command, ExitCode};

/// The only supported target (Windows x64). Filtering
/// keeps dependencies for other platforms out of the checked graph.
const TARGET: &str = "x86_64-pc-windows-msvc";

fn main() -> ExitCode {
    match run() {
        Ok(violations) if violations.is_empty() => {
            println!("architecture check passed");
            ExitCode::SUCCESS
        }
        Ok(violations) => {
            for violation in &violations {
                eprintln!("error: {violation}");
            }
            eprintln!(
                "architecture check failed: {} violation(s)",
                violations.len()
            );
            ExitCode::from(1)
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<Vec<arch_check::Violation>, String> {
    let allowlist_path = env::args()
        .nth(1)
        .ok_or("usage: arch-check <allowlist-path>")?;
    let allowlist = fs::read_to_string(&allowlist_path)
        .map_err(|error| format!("cannot read allowlist {allowlist_path}: {error}"))?;
    let metadata = cargo_metadata()?;
    arch_check::check(&metadata, &allowlist).map_err(|error| error.to_string())
}

fn cargo_metadata() -> Result<String, String> {
    // Cargo sets CARGO for `cargo run`; fall back to PATH otherwise.
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(&cargo)
        .args(["metadata", "--format-version", "1", "--locked"])
        .args(["--filter-platform", TARGET])
        .output()
        .map_err(|error| format!("cannot run {cargo} metadata: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|error| format!("cargo metadata output: {error}"))
}
