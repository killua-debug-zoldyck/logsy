//! The writer of each scenario. Each records what it wrote in its
//! `Progress` and, where the scenario's supported condition needs it,
//! waits for the monitor before rotating or truncating.

use std::fs::{self, OpenOptions};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::support::{DenyRead, Progress, WriterDone, append, must, record, rounds};

/// Records per burst between two rotations, truncations or outages.
const BURST: u64 = 300;

fn burst(path: &Path, tag: &str, next: &mut u64, progress: &Progress) {
    for _ in 0..BURST {
        append(path, &record(tag, *next));
        *next += 1;
        progress.written.fetch_add(1, Ordering::SeqCst);
        if next.is_multiple_of(50) {
            std::thread::sleep(Duration::from_micros(500));
        }
    }
}

/// Appends records tagged `tag`, concurrently with other appenders of the
/// same file.
pub fn appender(path: &Path, tag: &str, progress: &Progress) {
    let _done = WriterDone(progress);
    let mut next = 0;
    for _ in 0..=rounds() {
        burst(path, tag, &mut next, progress);
    }
}

/// Rotates by rename: the file is renamed to `<name>.<n>` and a new one is
/// created at the path. Supported condition: at most one rotation between
/// two polls, so before rotating again it waits until the monitor switched
/// to the previous new file.
pub fn renamer(path: &Path, progress: &Progress) {
    let _done = WriterDone(progress);
    // Record 0 was written before the monitor started.
    let mut next = 1;
    burst(path, "R", &mut next, progress);
    for rotation in 1..=rounds() {
        let rotated = path.with_extension(format!("log.{rotation}"));
        must(fs::rename(path, &rotated), "rotate by rename");
        burst(path, "R", &mut next, progress);
        progress.wait("the monitor to switch files", |progress| {
            progress.generation.load(Ordering::SeqCst) >= rotation
        });
    }
}

/// Rotates by copy-truncate: the file is copied to `<name>.<n>` and
/// emptied, and writing continues. Supported condition: the monitor has
/// read everything written before the truncation (bytes written after the
/// copy and before the truncation are lost by copy-truncate itself), so it
/// waits until the monitor caught up.
pub fn copy_truncater(path: &Path, progress: &Progress) {
    let _done = WriterDone(progress);
    // Record 0 was written before the monitor started.
    let mut next = 1;
    for rotation in 1..=rounds() {
        burst(path, "C", &mut next, progress);
        progress.wait_caught_up("the monitor to read before truncating");
        let copy = path.with_extension(format!("log.{rotation}"));
        must(fs::copy(path, &copy), "copy");
        let file = must(
            OpenOptions::new().write(true).open(path),
            "open to truncate",
        );
        must(file.set_len(0), "truncate");
    }
    burst(path, "C", &mut next, progress);
}

/// Loses read access (as a share does) while writing goes on, until the
/// monitor has seen the source fail; then access returns.
pub fn disconnecter(path: &Path, progress: &Progress) {
    let _done = WriterDone(progress);
    // Record 0 was written before the monitor started.
    let mut next = 1;
    burst(path, "D", &mut next, progress);
    for outage in 1..=rounds() {
        let deny = DenyRead::new(path);
        burst(path, "D", &mut next, progress);
        progress.wait("the monitor to see the outage", |progress| {
            u64::from(progress.max_failures.load(Ordering::SeqCst)) >= 1
        });
        drop(deny);
        progress.wait_caught_up("the monitor to recover");
        progress.max_failures.store(0, Ordering::SeqCst);
        let _ = outage;
    }
    burst(path, "D", &mut next, progress);
}
