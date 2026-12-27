//! A panic says where it happened, never what its message held: a message
//! can quote log text, as a failed `str` slice quotes its string.
//!
//! The hook is for the whole process, so each test runs itself again as a
//! child that installs it and panics, and reads what the child wrote.

use std::ffi::OsString;
use std::process::Command;

/// Set in the child.
const CHILD: &str = "LOGSY_QUIET_PANICS_CHILD";
/// Stands for log text that a panic message quotes.
const MARKER: &str = "marker-7f3c-secret-log-text";

fn is_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

/// Runs `test` of this binary again as a child and returns its standard
/// error, after checking that neither stream holds the marker.
fn child_stderr(test: &str) -> String {
    let me = std::env::current_exe().unwrap_or_else(|error| panic!("{error}"));
    let child = Command::new(me)
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env_remove("RUST_BACKTRACE")
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let stderr = String::from_utf8_lossy(&child.stderr).into_owned();
    let stdout = String::from_utf8_lossy(&child.stdout);
    assert!(!child.status.success(), "the child's last panic fails it");
    assert!(!stderr.contains(MARKER), "{stderr}");
    assert!(!stdout.contains(MARKER), "{stdout}");
    stderr
}

#[test]
fn a_panic_names_its_place_and_leaves_out_its_message() {
    if is_child() {
        logsy_app::install_quiet_panic_hook();
        // In a thread, as in a worker whose panic is caught.
        let worker = std::thread::Builder::new()
            .name("worker".to_owned())
            .spawn(|| panic!("cannot slice {MARKER}"));
        let joined = worker.map(std::thread::JoinHandle::join);
        assert!(matches!(joined, Ok(Err(_))));
        let text = String::from(MARKER);
        // A slice that is not on a character boundary quotes its string.
        let cut = std::hint::black_box(text.len() + 1);
        let _ = &text[..cut];
        return;
    }
    let stderr = child_stderr("a_panic_names_its_place_and_leaves_out_its_message");
    assert_eq!(
        stderr.matches("logsy: internal error").count(),
        2,
        "{stderr}"
    );
    assert!(stderr.contains("thread 'worker'"), "{stderr}");
    assert!(stderr.contains("quiet_panics.rs:"), "{stderr}");
}

#[test]
fn starting_logsy_installs_the_hook() {
    if is_child() {
        // Help opens no window and returns.
        let started = logsy_app::ui::run(["--help"].map(OsString::from).into_iter());
        assert!(started.is_ok());
        panic!("after start {MARKER}");
    }
    let stderr = child_stderr("starting_logsy_installs_the_hook");
    assert_eq!(
        stderr.matches("logsy: internal error").count(),
        1,
        "{stderr}"
    );
}
