use std::path::PathBuf;

use logsy_bench::{ExternalCommand, run_external};

use crate::support::{Dataset, fact, must, plan};

fn cmd(args: &[&str]) -> ExternalCommand {
    ExternalCommand {
        program: PathBuf::from("cmd.exe"),
        args: args.iter().map(|arg| (*arg).to_owned().into()).collect(),
        cached_file: None,
    }
}

#[test]
fn an_installed_program_is_run_and_timed() {
    let report = must(run_external(&cmd(&["/C", "exit 0"]), &plan(2)));
    assert_eq!(fact(&report, "exit_codes"), "0,0");
    assert_eq!(report.measurements("wall_ms").expect("metric").count(), 2);
}

#[test]
fn a_failing_exit_code_is_reported_not_hidden() {
    // Search tools use exit codes for "no match", so a code is a result to
    // show, not an error.
    let report = must(run_external(&cmd(&["/C", "exit 3"]), &plan(1)));
    assert_eq!(fact(&report, "exit_codes"), "3");
}

#[test]
fn the_named_file_is_prepared_for_the_cache_state() {
    let data = Dataset::small();
    let command = ExternalCommand {
        cached_file: Some(data.path().to_owned()),
        ..cmd(&["/C", "exit 0"])
    };
    let report = must(run_external(&command, &plan(1)));
    assert_eq!(fact(&report, "bytes"), data.summary.bytes.to_string());
    let missing = ExternalCommand {
        cached_file: Some(PathBuf::from("no-such-file.log")),
        ..cmd(&["/C", "exit 0"])
    };
    assert!(run_external(&missing, &plan(1)).is_err());
}

#[test]
fn a_program_that_is_not_installed_is_an_error_naming_it() {
    let command = ExternalCommand {
        program: PathBuf::from("no-such-program-for-logsy.exe"),
        args: Vec::new(),
        cached_file: None,
    };
    let error = run_external(&command, &plan(1)).expect_err("missing program");
    assert!(
        error.to_string().contains("no-such-program-for-logsy.exe"),
        "{error}"
    );
}
