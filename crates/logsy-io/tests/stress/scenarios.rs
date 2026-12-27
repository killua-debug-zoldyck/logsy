//! One monitor follows four sources while their writers stress them.
//!
//! # Supported conditions
//!
//! Every record is delivered exactly once, in order within its file
//! generation, when:
//!
//! - writers append whole records, from one or several threads;
//! - a rename rotation is followed by at least one poll before the next
//!   one (the old file is drained, then the new one is read);
//! - a copy-truncate happens after Logsy has read what was written before
//!   it (bytes written between the copy and the truncation are lost by
//!   copy-truncate itself, for any reader);
//! - read access is lost and comes back while Logsy's handle stays valid
//!   (the follower keeps its place).
//!
//! Not supported, and not asserted: two rotations between polls (the
//! middle file is never seen), copy-truncate while Logsy lags behind, a
//! same-size replacement within one timestamp tick without file IDs, and
//! a handle that fails on a real share (the path is reopened as a new
//! generation and read again from its start, a `Reset` the view shows).

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use logsy_io::{
    EncodingChoice, FollowEvent, FollowedSource, PollConfig, ReadLimits, RetryPolicy,
    SourceMonitor, SourceStatus,
};
use logsy_model::SourceId;

use crate::check::{Delivered, every_record_exactly_once};
use crate::support::{AbortOnPanic, DEADLINE, Progress, TempDir, append, must, record};
use crate::writers::{appender, copy_truncater, disconnecter, renamer};

const APPEND: u64 = 1;
const RENAME: u64 = 2;
const COPY_TRUNCATE: u64 = 3;
const DISCONNECT: u64 = 4;

fn follow(path: &Path) -> FollowedSource {
    must(
        FollowedSource::open(path, EncodingChoice::Detect, ReadLimits::default()),
        "follow",
    )
}

#[test]
fn concurrent_writers_lose_and_repeat_nothing() {
    let dir = TempDir::new("all");
    let paths: Vec<_> = ["append", "rename", "copy", "disconnect"]
        .iter()
        .map(|name| dir.path().join(format!("{name}.log")))
        .collect();
    // Each source starts with one record, so its first generation exists.
    let first = [
        ("A0", APPEND),
        ("R", RENAME),
        ("C", COPY_TRUNCATE),
        ("D", DISCONNECT),
    ];
    let mut counts = [1u64, 1, 1, 1];
    for (path, (tag, _)) in paths.iter().zip(first) {
        append(path, &record(tag, 0));
    }

    let progress = [
        Progress::with_writers(2),
        Progress::with_writers(1),
        Progress::with_writers(1),
        Progress::with_writers(1),
    ];
    for (progress, count) in progress.iter().zip(counts) {
        progress.written.store(count, Ordering::SeqCst);
    }
    let start = Instant::now();
    let mut monitor = SourceMonitor::with_retry_policy(
        must(
            PollConfig::new(Duration::from_millis(10), Duration::from_millis(20), 64),
            "poll config",
        ),
        must(
            RetryPolicy::new(Duration::from_millis(10), Duration::from_millis(40), 100),
            "retry policy",
        ),
    );
    for (index, path) in paths.iter().enumerate() {
        monitor.add(SourceId::from_raw(index as u64 + 1), follow(path), start);
    }
    let mut delivered: Vec<Delivered> = (0..4).map(|_| Delivered::default()).collect();

    std::thread::scope(|scope| {
        let (append_path, rename_path, copy_path, disconnect_path) =
            (&paths[0], &paths[1], &paths[2], &paths[3]);
        let [
            append_progress,
            rename_progress,
            copy_progress,
            disconnect_progress,
        ] = &progress;
        scope.spawn(move || appender(append_path, "A1", append_progress));
        scope.spawn(move || appender(append_path, "A2", append_progress));
        scope.spawn(move || renamer(rename_path, rename_progress));
        scope.spawn(move || copy_truncater(copy_path, copy_progress));
        scope.spawn(move || disconnecter(disconnect_path, disconnect_progress));

        // The monitor runs on this thread until every writer finished and
        // every record was delivered; it fails if nothing moves for the
        // deadline.
        let _abort = AbortOnPanic(&progress);
        let mut last_change = Instant::now();
        let mut last_state = (u64::MAX, u64::MAX);
        loop {
            let now = Instant::now();
            let reports = monitor.tick(now, |id, event| {
                let index = (id.get() - 1) as usize;
                match event {
                    FollowEvent::Appended { bytes, .. } => delivered[index].append(bytes),
                    FollowEvent::Reset { generation, .. } => {
                        delivered[index].reset();
                        progress[index]
                            .generation
                            .store(u64::from(generation.get()), Ordering::SeqCst);
                    }
                    FollowEvent::Idle { .. } | FollowEvent::Missing => {}
                }
            });
            for report in &reports {
                let index = (report.source.get() - 1) as usize;
                if let SourceStatus::Retrying { failures } = report.status {
                    progress[index]
                        .max_failures
                        .fetch_max(failures, Ordering::SeqCst);
                }
                assert!(
                    !matches!(report.status, SourceStatus::Disconnected { .. }),
                    "source {} disconnected: {:?}",
                    index + 1,
                    report.result
                );
            }
            for (progress, delivered) in progress.iter().zip(&delivered) {
                progress
                    .delivered
                    .store(delivered.records(), Ordering::SeqCst);
            }
            let finished = progress.iter().all(|progress| {
                progress.is_done()
                    && progress.delivered.load(Ordering::SeqCst)
                        == progress.written.load(Ordering::SeqCst)
            });
            if finished {
                break;
            }
            let state = progress
                .iter()
                .fold((0, 0), |(delivered, written), progress| {
                    (
                        delivered + progress.delivered.load(Ordering::SeqCst),
                        written + progress.written.load(Ordering::SeqCst),
                    )
                });
            if state != last_state {
                last_state = state;
                last_change = Instant::now();
            }
            assert!(
                last_change.elapsed() < DEADLINE,
                "monitor stalled: {progress:?}"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    });

    for (count, progress) in counts.iter_mut().zip(&progress) {
        *count = progress.written.load(Ordering::SeqCst);
    }
    // The two appenders share the append file's count; the seeded record
    // is A0.
    let appended = counts[0] - 1;
    every_record_exactly_once(
        &delivered[0],
        &[("A0", 1), ("A1", appended / 2), ("A2", appended / 2)],
    );
    every_record_exactly_once(&delivered[1], &[("R", counts[1])]);
    every_record_exactly_once(&delivered[2], &[("C", counts[2])]);
    every_record_exactly_once(&delivered[3], &[("D", counts[3])]);

    let rounds = crate::support::rounds() as usize;
    assert_eq!(delivered[0].generations.len(), 1);
    assert_eq!(
        delivered[1].generations.len(),
        rounds + 1,
        "one generation per file"
    );
    assert_eq!(
        delivered[2].generations.len(),
        rounds + 1,
        "one generation per truncation"
    );
    assert_eq!(
        delivered[3].generations.len(),
        1,
        "outages keep the generation"
    );
    for index in 0..4 {
        assert_eq!(
            monitor.status(SourceId::from_raw(index + 1)),
            Some(SourceStatus::Connected)
        );
    }
}
