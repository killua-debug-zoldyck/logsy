//! The `logsy-bench` binary, run as a user would.

use std::process::{Command, Output, Stdio};

use crate::support::{Dataset, must};

fn run(args: &[&str]) -> Output {
    must(
        Command::new(env!("CARGO_BIN_EXE_logsy-bench"))
            .args(args)
            .stdin(Stdio::null())
            .output(),
    )
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn an_index_run_prints_its_build_parameters_and_measurements() {
    let data = Dataset::small();
    let path = data.path().to_string_lossy().into_owned();
    let output = run(&["index", &path, "--interval", "512", "--runs", "2"]);
    let stdout = text(&output.stdout);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let build = if cfg!(debug_assertions) {
        "build=debug"
    } else {
        "build=release"
    };
    for expected in [
        build,
        "workload=index",
        "cache=warm",
        "runs=2",
        "interval=512",
        "index_ms min=",
        " median=",
        " p95=",
        " max=",
    ] {
        assert!(stdout.contains(expected), "{expected} missing in {stdout}");
    }
    assert!(!stdout.contains(&path), "the report must not name the path");
}

#[test]
fn every_workload_is_reachable() {
    let data = Dataset::small();
    let path = data.path().to_string_lossy().into_owned();
    for args in [
        &["goto", &path, "--lookups", "5", "--runs", "1"][..],
        &[
            "search",
            &path,
            "--literal",
            "ERROR",
            "--regex",
            "a+",
            "--runs",
            "1",
        ],
        &[
            "search",
            &path,
            "--literal",
            "error",
            "--ignore-case",
            "--keep",
            "5",
            "--runs",
            "1",
        ],
        &[
            "aggregate",
            "--samples",
            "1000",
            "--buckets",
            "2",
            "--runs",
            "1",
        ],
        &["merge", "--events", "1000", "--sources", "2", "--runs", "1"],
        &["external", "--runs", "1", "--", "cmd.exe", "/C", "exit 0"],
        &["index", &path, "--runs", "1", "--cache", "cold", "--hold"],
    ] {
        let output = run(args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            text(&output.stderr)
        );
        assert!(text(&output.stdout).contains(&format!("workload={}", args[0])));
    }
}

#[test]
fn wrong_arguments_print_usage_and_exit_2() {
    for args in [
        &[][..],
        &["fly"],
        &["index"],
        &["index", "x.log", "--interval"],
        &["index", "x.log", "--interval", "many"],
        &["index", "x.log", "--literal", "a"],
        &["aggregate", "--cache", "lukewarm"],
        &["external", "--runs", "1"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(text(&output.stderr).contains("usage:"), "{args:?}");
    }
}

#[test]
fn a_failing_workload_exits_1_with_its_reason() {
    let output = run(&["index", "no-such-file.log"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("no-such-file.log"));
}
