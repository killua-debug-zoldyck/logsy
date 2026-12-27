//! A monitor reconciles each source with what is on disk whenever it is
//! due, so changes are found whether or not a notification arrived, and the
//! work per reconcile is bounded.

use std::time::Instant;

use logsy_io::{
    EncodingChoice, FollowEvent, FollowedSource, ReadLimits, ReconcileOutcome, SourceMonitor,
};
use logsy_model::{CancellationToken, SourceId};

use crate::support::{TempDir, append, config, ms, must};

fn follow(path: &std::path::Path, limits: ReadLimits) -> FollowedSource {
    must(
        FollowedSource::open(path, EncodingChoice::Detect, limits),
        "follow",
    )
}

/// Runs one tick and returns the bytes each source delivered.
fn tick(monitor: &mut SourceMonitor, now: Instant) -> Vec<(u64, Vec<u8>)> {
    let mut seen = Vec::new();
    let reports = monitor.tick(now, |source, event| {
        if let FollowEvent::Appended { bytes, .. } = event {
            seen.push((source.get(), bytes.to_vec()));
        }
    });
    for report in reports {
        must(report.result, "reconcile");
    }
    seen
}

#[test]
fn a_change_without_notification_is_found_when_the_source_is_next_due() {
    let dir = TempDir::new("missed");
    let path = dir.file("app.log", b"one\n");
    let start = Instant::now();
    let mut monitor = SourceMonitor::new(config(8));
    monitor.add(
        SourceId::from_raw(1),
        follow(&path, ReadLimits::default()),
        start,
    );
    assert_eq!(tick(&mut monitor, start), [(1, b"one\n".to_vec())]);

    append(&path, b"two\n");

    assert!(tick(&mut monitor, start + ms(50)).is_empty(), "not due yet");
    assert_eq!(monitor.next_due(), Some(start + ms(100)));
    assert_eq!(
        tick(&mut monitor, start + ms(100)),
        [(1, b"two\n".to_vec())]
    );
}

#[test]
fn a_cancelled_tick_stops_after_the_read_it_is_doing_and_loses_nothing() {
    let dir = TempDir::new("cancelled");
    let start = Instant::now();
    let mut monitor = SourceMonitor::new(config(64));
    for (id, name) in [(1, "a.log"), (2, "b.log")] {
        let path = dir.file(name, b"0123456789");
        let reads = must(ReadLimits::new(4), "limits");
        monitor.add(SourceId::from_raw(id), follow(&path, reads), start);
    }
    let cancel = CancellationToken::new();
    let mut seen = Vec::new();
    let reports = monitor.tick_unless(start, &cancel, |source, event| {
        if let FollowEvent::Appended { bytes, .. } = event {
            seen.push((source.get(), bytes.to_vec()));
        }
        cancel.cancel();
    });
    assert_eq!(seen, [(1, b"0123".to_vec())], "one read, of one source");
    let reported: Vec<_> = reports.iter().map(|report| report.source.get()).collect();
    assert_eq!(reported, [1], "nothing is said of the one not looked at");
    let rest: Vec<_> = tick(&mut monitor, start + ms(100));
    let of = |id: u64| -> Vec<u8> {
        let parts = rest.iter().filter(|(source, _)| *source == id);
        parts.flat_map(|(_, bytes)| bytes.clone()).collect()
    };
    assert_eq!((of(1), of(2)), (b"456789".to_vec(), b"0123456789".to_vec()));
}

#[test]
fn a_notification_reconciles_the_source_before_it_is_due() {
    let dir = TempDir::new("notified");
    let path = dir.file("app.log", b"");
    let start = Instant::now();
    let mut monitor = SourceMonitor::new(config(8));
    monitor.add(
        SourceId::from_raw(1),
        follow(&path, ReadLimits::default()),
        start,
    );
    tick(&mut monitor, start);

    append(&path, b"urgent\n");
    monitor.notify(SourceId::from_raw(1), start + ms(5));

    assert_eq!(
        tick(&mut monitor, start + ms(5)),
        [(1, b"urgent\n".to_vec())]
    );
}

#[test]
fn a_notification_for_everything_reconciles_every_source() {
    // When the notification buffer overflows, which files changed is lost:
    // every source is reconciled.
    let dir = TempDir::new("overflow");
    let first = dir.file("a.log", b"");
    let second = dir.file("b.log", b"");
    let start = Instant::now();
    let mut monitor = SourceMonitor::new(config(8));
    monitor.add(
        SourceId::from_raw(1),
        follow(&first, ReadLimits::default()),
        start,
    );
    monitor.add(
        SourceId::from_raw(2),
        follow(&second, ReadLimits::default()),
        start,
    );
    tick(&mut monitor, start);

    append(&first, b"a\n");
    append(&second, b"b\n");
    monitor.notify_all(start + ms(1));

    assert_eq!(
        tick(&mut monitor, start + ms(1)),
        [(1, b"a\n".to_vec()), (2, b"b\n".to_vec())]
    );
}

#[test]
fn a_reconcile_reads_at_most_its_budget_and_continues_on_the_next_tick() {
    let dir = TempDir::new("budget");
    let path = dir.file("app.log", &[b'x'; 100]);
    let start = Instant::now();
    let limits = must(ReadLimits::new(10), "limits");
    let mut monitor = SourceMonitor::new(config(3));
    monitor.add(SourceId::from_raw(1), follow(&path, limits), start);

    let mut outcomes = Vec::new();
    let mut total = 0;
    let mut now = start;
    for _ in 0..4 {
        let reports = monitor.tick(now, |_, event| {
            if let FollowEvent::Appended { bytes, .. } = event {
                total += bytes.len();
            }
        });
        outcomes.extend(
            reports
                .into_iter()
                .map(|report| must(report.result, "reconcile")),
        );
        now = must(monitor.next_due().ok_or("a source"), "next due");
    }

    assert_eq!(
        outcomes,
        [
            ReconcileOutcome {
                events: 3,
                changed: true,
                budget_exhausted: true
            },
            ReconcileOutcome {
                events: 3,
                changed: true,
                budget_exhausted: true
            },
            ReconcileOutcome {
                events: 3,
                changed: true,
                budget_exhausted: true
            },
            ReconcileOutcome {
                events: 1,
                changed: true,
                budget_exhausted: false
            },
        ]
    );
    assert_eq!(total, 100);
}

#[test]
fn a_failing_source_is_reported_and_the_others_continue() {
    let dir = TempDir::new("failing");
    let broken = dir.file("broken.log", b"old\n");
    let good = dir.file("good.log", b"");
    let start = Instant::now();
    let mut monitor = SourceMonitor::new(config(8));
    monitor.add(
        SourceId::from_raw(1),
        follow(&broken, ReadLimits::default()),
        start,
    );
    monitor.add(
        SourceId::from_raw(2),
        follow(&good, ReadLimits::default()),
        start,
    );
    tick(&mut monitor, start);

    // The broken source's path now names a folder, which cannot be read.
    must(
        std::fs::rename(&broken, broken.with_extension("old")),
        "move away",
    );
    must(std::fs::create_dir(&broken), "folder in its place");
    append(&good, b"ok\n");
    monitor.notify_all(start + ms(1));
    let mut seen = Vec::new();
    let reports = monitor.tick(start + ms(1), |source, event| {
        if let FollowEvent::Appended { bytes, .. } = event {
            seen.push((source.get(), bytes.to_vec()));
        }
    });

    let results: Vec<_> = reports
        .iter()
        .map(|report| (report.source.get(), report.result.is_ok()))
        .collect();
    assert_eq!(results, [(1, false), (2, true)]);
    assert_eq!(seen, [(2, b"ok\n".to_vec())]);
}

#[test]
fn sources_can_be_removed() {
    let dir = TempDir::new("remove");
    let path = dir.file("app.log", b"");
    let start = Instant::now();
    let mut monitor = SourceMonitor::new(config(8));
    monitor.add(
        SourceId::from_raw(1),
        follow(&path, ReadLimits::default()),
        start,
    );

    assert!(monitor.remove(SourceId::from_raw(7)).is_none());
    assert!(monitor.remove(SourceId::from_raw(1)).is_some());
    assert_eq!(monitor.next_due(), None);
    assert!(monitor.tick(start, |_, _| {}).is_empty());
}
