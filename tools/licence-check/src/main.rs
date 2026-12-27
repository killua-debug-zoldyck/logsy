//! Command-line entry point: `licence-check <policy-path> [--write]`.
//!
//! Checks every package compiled for Windows x64 against the policy, and that
//! the committed inventory and notices are up to date; `--write` writes them
//! instead. Exits with 0 when everything is allowed and current, 1 when not,
//! and 2 when the check could not run.

use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

use licence_check::{
    CompiledTrees, LicencePolicy, Packages, find_violations, is_current, render_inventory,
    render_notices, unused_exceptions,
};

/// The only supported target (Windows x64).
const TARGET: &str = "x86_64-pc-windows-msvc";

/// The crate that becomes the Logsy executable. Only its dependencies ship.
const PRODUCT_CRATE: &str = "logsy-app";

const INVENTORY_PATH: &str = "docs/licence-inventory.md";
const NOTICES_PATH: &str = "THIRD-PARTY-NOTICES.txt";

const USAGE: &str = "usage: licence-check <policy-path> [--write]";

fn main() -> ExitCode {
    match run() {
        Ok(0) => {
            println!("licence check passed");
            ExitCode::SUCCESS
        }
        Ok(problems) => {
            eprintln!("licence check failed: {problems} problem(s)");
            ExitCode::from(1)
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}

/// Returns the number of problems, each of which it has printed.
fn run() -> Result<usize, String> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let (policy_path, write) = match arguments.as_slice() {
        [path] => (path, false),
        [path, flag] if flag == "--write" => (path, true),
        _ => return Err(USAGE.to_owned()),
    };
    let policy = fs::read_to_string(policy_path)
        .map_err(|error| format!("cannot read the policy {policy_path}: {error}"))?;
    let policy = LicencePolicy::parse(&policy).map_err(|error| error.to_string())?;
    let packages =
        Packages::new(&metadata()?, &compiled_trees()?).map_err(|error| error.to_string())?;

    let mut problems = 0;
    for violation in find_violations(&packages, &policy) {
        eprintln!("error: {violation}");
        problems += 1;
    }
    for crate_name in unused_exceptions(&packages, &policy) {
        println!("note: the exception for {crate_name} is not used");
    }
    let notices = render_notices(&packages, &policy).map_err(|error| error.to_string())?;
    for package in &notices.without_text {
        println!("note: {package} ships no licence file");
    }
    for (path, text) in [
        (INVENTORY_PATH, render_inventory(&packages)),
        (NOTICES_PATH, notices.text),
    ] {
        let file = packages.workspace_root().join(path);
        if write {
            fs::write(&file, text).map_err(|error| format!("cannot write {path}: {error}"))?;
        } else if !is_up_to_date(&file, path, &text)? {
            eprintln!(
                "error: {path} is out of date; run \
                 `cargo run -p licence-check -- {policy_path} --write`"
            );
            problems += 1;
        }
    }
    Ok(problems)
}

fn is_up_to_date(file: &Path, path: &str, text: &str) -> Result<bool, String> {
    let committed =
        fs::read_to_string(file).map_err(|error| format!("cannot read {path}: {error}"))?;
    Ok(is_current(&committed, text))
}

fn metadata() -> Result<String, String> {
    cargo(&["metadata", "--format-version", "1", "--locked"])
}

fn compiled_trees() -> Result<CompiledTrees, String> {
    let tree = |selection: &[&str], edges: &str| {
        let mut arguments = vec!["tree", "--locked", "--target", TARGET, "--prefix", "none"];
        arguments.extend(["--format", "{p}", "--edges", edges]);
        arguments.extend(selection);
        cargo(&arguments)
    };
    Ok(CompiledTrees {
        product: tree(&["--package", PRODUCT_CRATE], "normal,no-proc-macro")?,
        product_and_build: tree(&["--package", PRODUCT_CRATE], "normal,build")?,
        workspace: tree(&["--workspace"], "normal,build,dev")?,
    })
}

fn cargo(arguments: &[&str]) -> Result<String, String> {
    // Cargo sets CARGO for `cargo run`; fall back to PATH otherwise.
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(&cargo)
        .args(arguments)
        .output()
        .map_err(|error| format!("cannot run {cargo}: {error}"))?;
    let command = arguments.first().copied().unwrap_or_default();
    if !output.status.success() {
        return Err(format!(
            "cargo {command} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|error| format!("cargo {command} output: {error}"))
}
