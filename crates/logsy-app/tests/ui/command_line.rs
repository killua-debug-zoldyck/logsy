//! What `logsy` accepts on the command line.

use std::ffi::OsString;
use std::path::PathBuf;

use logsy_app::ui::{CommandLine, USAGE};

fn parse(arguments: &[&str]) -> Result<CommandLine, String> {
    CommandLine::parse(arguments.iter().map(OsString::from)).map_err(|error| error.to_string())
}

fn open(paths: &[&str]) -> Result<CommandLine, String> {
    Ok(CommandLine::OpenWindow {
        paths: paths.iter().map(PathBuf::from).collect(),
    })
}

#[test]
fn no_argument_opens_the_window_without_a_file() {
    assert_eq!(parse(&[]), open(&[]));
}

#[test]
fn help_is_shown_on_request() {
    for argument in ["-h", "--help", "/?"] {
        assert_eq!(parse(&[argument]), Ok(CommandLine::ShowHelp), "{argument}");
    }
    assert!(USAGE.contains("logsy"));
}

#[test]
fn everything_else_is_a_path_in_the_order_given() {
    let paths = [r"C:\b.log", "a.log", r"\\server\logs"];
    assert_eq!(parse(&paths), open(&paths));
}

#[test]
fn an_unknown_option_is_refused_and_named() {
    for option in ["--no-such-option", "-x"] {
        let message = parse(&["a.log", option]).expect_err("it means nothing");
        assert!(message.contains(option), "{message}");
    }
}

#[test]
fn after_two_dashes_everything_is_a_path() {
    assert_eq!(parse(&["--", "-x", "--help"]), open(&["-x", "--help"]));
}
