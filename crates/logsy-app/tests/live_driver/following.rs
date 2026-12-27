use std::fs;
use std::time::{Duration, Instant};

use logsy_app::Availability;
use logsy_io::{PollConfig, ResetReason};

use crate::support::{DEADLINE, Files, append, fast, must};

#[test]
fn appended_lines_arrive_also_one_that_is_not_finished() {
    let mut files = Files::new(fast());
    let source = files.follow("a.log", "one\n");
    files.wait_for_lines(source, 1);
    let path = files.path("a.log");
    append(&path, "two\nthr");
    files.wait_for_lines(source, 3);
    let latest = files.now(source).live.latest();
    assert!(latest.is_some_and(|latest| latest.partial && latest.position.line == 3));
    append(&path, "ee\n");
    files.wait("the end of the line", |now| {
        let latest = now.get(&source).and_then(|now| now.live.latest());
        latest.is_some_and(|latest| !latest.partial)
    });
    let now = files.now(source);
    assert_eq!((now.line_count, now.source_len), (3, 14));
    assert_eq!(now.indexed_bytes, 14);
    assert_eq!(now.reset, None);
}

#[test]
fn a_rotated_file_is_followed_as_another_generation_with_its_own_file() {
    let mut files = Files::new(fast());
    let source = files.follow("a.log", "old one\nold two\n");
    files.wait_for_lines(source, 2);
    let path = files.path("a.log");
    must(fs::rename(&path, files.path("a.log.1")));
    must(fs::write(&path, "new\n"));
    files.wait("the new file", |now| {
        now.get(&source)
            .is_some_and(|now| now.line_count == 1 && now.reset.is_some())
    });
    let now = files.now(source);
    assert_eq!(now.reset, Some(ResetReason::Replaced));
    assert_eq!(now.index.generation().get(), 1);
    assert_eq!(now.live.generation().get(), 1);
    let mut bytes = [0; 8];
    let read = must(
        now.reader
            .read_at(logsy_model::ByteOffset::new(0), &mut bytes),
    );
    assert_eq!(&bytes[..read], b"new\n", "the reader is of the new file");
}

#[test]
fn a_truncated_file_starts_again() {
    let mut files = Files::new(fast());
    let source = files.follow("a.log", "one\ntwo\nthree\n");
    files.wait_for_lines(source, 3);
    let file = must(fs::OpenOptions::new().write(true).open(files.path("a.log")));
    must(file.set_len(0));
    files.wait("the truncation", |now| {
        now.get(&source)
            .is_some_and(|now| now.reset == Some(ResetReason::Truncated))
    });
    append(&files.path("a.log"), "again\n");
    files.wait_for_lines(source, 1);
}

#[test]
fn a_missing_file_is_said_to_be_missing_until_it_is_back() {
    let mut files = Files::new(fast());
    let source = files.follow("a.log", "one\n");
    files.wait_for_lines(source, 1);
    let (path, hidden) = (files.path("a.log"), files.path("hidden"));
    must(fs::rename(&path, &hidden));
    let is = |wanted: Availability| {
        move |now: &std::collections::BTreeMap<_, logsy_app::SourceNow>| {
            now.get(&source)
                .is_some_and(|now| now.live.availability() == wanted)
        }
    };
    files.wait("missing", is(Availability::Missing));
    assert_eq!(files.now(source).line_count, 1, "what was read stays");
    must(fs::rename(&hidden, &path));
    files.wait("back", is(Availability::Live));
}

#[test]
fn a_notification_brings_a_change_long_before_the_next_poll() {
    let slow = Duration::from_secs(50);
    let mut files = Files::new(must(PollConfig::new(slow, slow, 64)));
    let source = files.follow("a.log", "one\n");
    files.wait_for_lines(source, 1);
    // Windows tells nothing about changes before the watcher's thread first
    // listens, and nobody learns when that is. So the file changes until one
    // change is noticed.
    let started = Instant::now();
    while files.now(source).line_count == 1 {
        assert!(started.elapsed() < DEADLINE, "no change is noticed");
        append(&files.path("a.log"), "more\n");
        std::thread::sleep(Duration::from_millis(50));
        files.look();
    }
}
