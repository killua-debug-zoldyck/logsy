//! A followed file that cannot be read, as on a network share that is slow
//! or gone: what the window says, and trying again.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use logsy_app::WorkbenchConfig;
use logsy_io::{PollConfig, RetryPolicy};

use crate::live::wait_for;
use crate::log_window::{Window, rows};
use crate::support::{append, must};
use crate::tabs::click_on;

const KEEPS_TRYING: &str = "This file cannot be read now. Logsy keeps trying.";
const STOPPED_TRYING: &str = "This file cannot be read. Logsy has stopped trying.";

/// The well-known SID of the Everyone group, for `icacls`.
const EVERYONE: &str = "*S-1-1-0";

/// Denies everyone reading the data of `path` until dropped. Only read-data
/// (`RD`) is denied, so a writer can still append and the file can still be
/// deleted.
struct DenyReading(PathBuf);

impl DenyReading {
    fn new(path: &Path) -> Self {
        icacls(path, &["/deny", &format!("{EVERYONE}:(RD)")]);
        Self(path.to_owned())
    }
}

impl Drop for DenyReading {
    fn drop(&mut self) {
        icacls(&self.0, &["/remove:d", EVERYONE]);
    }
}

fn icacls(path: &Path, args: &[&str]) {
    let status = must(Command::new("icacls").arg(path).args(args).status());
    assert!(status.success(), "icacls {args:?} failed: {status}");
}

/// A window following `app.log`, polled every few milliseconds. A failed
/// read is tried again only after a minute, so no test waits for one, and
/// the source gives up after `attempts` failures.
fn following(contents: &[u8], attempts: u32) -> (Window, PathBuf) {
    let (min, max) = (Duration::from_millis(10), Duration::from_millis(20));
    let minute = Duration::from_secs(60);
    let mut window = Window::with_config(WorkbenchConfig {
        poll: must(PollConfig::new(min, max, 64)),
        retry: must(RetryPolicy::new(minute, minute, attempts)),
        ..WorkbenchConfig::default()
    });
    let path = window.log("app.log", contents);
    window.main.open(std::slice::from_ref(&path));
    window.settle();
    (window, path)
}

fn shown(window: &mut Window) -> Vec<String> {
    rows(&window.settle())
        .into_iter()
        .map(|(_, text)| text)
        .collect()
}

#[test]
fn a_file_that_cannot_be_read_now_says_logsy_keeps_trying() {
    let (mut window, path) = following(b"one\ntwo\n", 3);
    let denied = DenyReading::new(&path);
    wait_for(&mut window, KEEPS_TRYING);
    let text = window.text();
    assert!(text.contains("Try again"), "{text}");
    assert!(!text.contains(STOPPED_TRYING), "{text}");
    assert_eq!(shown(&mut window), ["one", "two"], "what was read stays");
    drop(denied);
}

#[test]
fn after_the_last_attempt_try_again_reads_on_without_losing_a_line() {
    let (mut window, path) = following(b"one\ntwo\n", 1);
    let denied = DenyReading::new(&path);
    append(&path, b"three\n");
    wait_for(&mut window, STOPPED_TRYING);
    // Logsy's open handle may still read "three" before the path fails.
    let before = shown(&mut window);

    drop(denied);
    append(&path, b"four\n");
    // Many polls later, a source that gave up is still not read on its own.
    thread::sleep(Duration::from_millis(200));
    let text = window.text();
    assert!(text.contains(STOPPED_TRYING), "{text}");
    assert_eq!(shown(&mut window), before);

    click_on(&mut window, "Try again", 0);
    wait_for(&mut window, "four");
    assert_eq!(shown(&mut window), ["one", "two", "three", "four"]);
    let text = window.text();
    assert!(!text.contains("cannot be read"), "{text}");
    assert!(!text.contains("Try again"), "{text}");
}
