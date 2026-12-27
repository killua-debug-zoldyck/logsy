use std::fs;
use std::time::{Duration, Instant};

use logsy_app::COMMAND_QUEUE_CAPACITY;
use logsy_io::PollConfig;

use crate::support::{Files, fast, must};

#[test]
fn a_removed_source_is_forgotten_and_its_file_released() {
    let mut files = Files::new(fast());
    let source = files.follow("a.log", "one\n");
    files.wait_for_lines(source, 1);
    files.driver().remove(source);
    files.wait("forgotten", |now| now.is_empty());
    files.session = None;
    files.now.clear();
    // Windows refuses to rename a folder that holds an open file.
    let moved = files.folder.join("moved");
    must(fs::rename(files.folder.join("logs"), moved));
}

#[test]
fn more_commands_than_fit_are_neither_lost_nor_waited_for() {
    let mut files = Files::new(fast());
    let keep = files.follow("keep.log", "one\n");
    let gone = files.follow("gone.log", "one\n");
    files.wait("both", |now| now.len() == 2);
    let started = Instant::now();
    for _ in 0..20 * COMMAND_QUEUE_CAPACITY {
        files.driver().retry(keep);
    }
    files.driver().remove(gone);
    assert!(started.elapsed() < Duration::from_secs(1), "it waited");
    files.wait("the last command", |now| !now.contains_key(&gone));
    assert!(files.now.contains_key(&keep));
}

#[test]
fn shutting_down_ends_a_sleeping_thread_at_once() {
    let slow = Duration::from_secs(50);
    let mut files = Files::new(must(PollConfig::new(slow, slow, 64)));
    let source = files.follow("a.log", "one\n");
    files.wait_for_lines(source, 1);
    let started = Instant::now();
    files.driver = None;
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn shutting_down_while_a_file_is_indexed_does_not_wait_for_its_end() {
    let mut files = Files::new(fast());
    let source = files.follow("large.log", &"0123456789abcde\n".repeat(64 * 65_536));
    files.wait("it started", |now| now.contains_key(&source));
    let started = Instant::now();
    files.driver = None;
    assert!(started.elapsed() < Duration::from_secs(5));
}
