//! The `log-gen` binary, run as a user would.

use std::fs;
use std::process::{Command, Output};

use log_gen::{Encoding, GeneratorConfig, generate};

use crate::support::fresh_dir;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_log-gen"))
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("cannot run log-gen: {error}"))
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn file_command_matches_library_output_and_prints_summary() {
    let dir = fresh_dir("cli-file");
    fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("cannot create dir: {error}"));
    let path = dir.join("out.log");
    let path_text = path.to_string_lossy().into_owned();

    let output = run(&[
        "file",
        &path_text,
        "--seed",
        "7",
        "--size",
        "8K",
        "--encoding",
        "utf16le",
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));

    let mut expected = Vec::new();
    let summary = generate(
        &GeneratorConfig {
            seed: 7,
            target_bytes: 8 * 1024,
            encoding: Encoding::Utf16Le,
            ..GeneratorConfig::default()
        },
        &mut expected,
    )
    .unwrap_or_else(|error| panic!("generation should succeed: {error}"));

    let written = fs::read(&path).unwrap_or_else(|error| panic!("cannot read output: {error}"));
    assert_eq!(written, expected);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(&format!("records={}", summary.records)),
        "stdout: {stdout}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn file_command_refuses_to_overwrite() {
    let dir = fresh_dir("cli-overwrite");
    fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("cannot create dir: {error}"));
    let path = dir.join("existing.log");
    fs::write(&path, b"keep me").unwrap_or_else(|error| panic!("cannot write: {error}"));

    let output = run(&["file", &path.to_string_lossy()]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("already exists"),
        "stderr: {}",
        stderr(&output)
    );
    assert_eq!(fs::read(&path).unwrap_or_default(), b"keep me");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rotation_command_writes_scenario() {
    let dir = fresh_dir("cli-rotation");
    let output = run(&[
        "rotation",
        &dir.to_string_lossy(),
        "--rotated-files",
        "3",
        "--size",
        "2K",
    ]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(dir.join("after").join("app.log.3").is_file());
    assert!(dir.join("before").join("app.log.2").is_file());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unknown_option_is_rejected_with_usage() {
    let output = run(&["file", "x.log", "--colour", "red"]);
    assert_eq!(output.status.code(), Some(2));
    let message = stderr(&output);
    assert!(message.contains("--colour"), "stderr: {message}");
    assert!(message.contains("usage"), "stderr: {message}");
}

#[test]
fn invalid_value_names_the_option() {
    let output = run(&["file", "x.log", "--size", "ten"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--size"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn invalid_configuration_is_reported() {
    let output = run(&["file", "x.log", "--malformed-per-mille", "2000"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("1000"),
        "stderr: {}",
        stderr(&output)
    );
}
