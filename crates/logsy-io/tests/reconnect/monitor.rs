//! The monitor retries unreachable sources with bounded backoff, at most
//! one retry attempt per tick, gives up after the configured attempts, and
//! reports every source's status.

use std::time::{Duration, Instant};

use logsy_io::{SourceMonitor, SourceStatus};
use logsy_model::SourceId;

use crate::support::{DenyRead, TempDir, append, follow, ms, poll_config, retry_policy};

fn id(raw: u64) -> SourceId {
    SourceId::from_raw(raw)
}

fn monitor() -> SourceMonitor {
    SourceMonitor::with_retry_policy(poll_config(), retry_policy())
}

#[test]
fn a_failing_source_backs_off_and_is_disconnected_after_its_attempts() {
    let dir = TempDir::new("backoff");
    let path = dir.file("app.log", b"one\n");
    let start = Instant::now();
    let mut monitor = monitor();
    monitor.add(id(1), follow(&path), start);
    monitor.tick(start, |_, _| {});
    assert_eq!(monitor.status(id(1)), Some(SourceStatus::Connected));

    let _deny = DenyRead::new(&path);
    // Failure 1 at t = 1 s; retries 1 s, then 2 s later; the third failure
    // gives up.
    let mut at = start + ms(1000);
    let reports = monitor.tick(at, |_, _| {});
    assert!(reports[0].result.is_err());
    assert_eq!(reports[0].status, SourceStatus::Retrying { failures: 1 });
    assert_eq!(monitor.next_due(), Some(at + ms(1000)));

    // Not due before its retry time, however often the caller ticks.
    assert!(monitor.tick(at + ms(999), |_, _| {}).is_empty());
    at += ms(1000);
    let reports = monitor.tick(at, |_, _| {});
    assert_eq!(reports[0].status, SourceStatus::Retrying { failures: 2 });
    assert_eq!(monitor.next_due(), Some(at + ms(2000)));

    at += ms(2000);
    let reports = monitor.tick(at, |_, _| {});
    assert_eq!(
        reports[0].status,
        SourceStatus::Disconnected { failures: 3 }
    );
    assert_eq!(
        monitor.status(id(1)),
        Some(SourceStatus::Disconnected { failures: 3 })
    );
    // A disconnected source is never retried on its own.
    assert_eq!(monitor.next_due(), None);
    assert!(
        monitor
            .tick(at + Duration::from_secs(3600), |_, _| {})
            .is_empty()
    );
}

#[test]
fn a_manual_retry_reconnects_and_nothing_is_lost() {
    let dir = TempDir::new("manual");
    let path = dir.file("app.log", b"one\n");
    let start = Instant::now();
    let mut monitor = SourceMonitor::with_retry_policy(
        poll_config(),
        logsy_io::RetryPolicy::new(ms(1000), ms(1000), 1).expect("policy"),
    );
    monitor.add(id(1), follow(&path), start);
    let mut seen = Vec::new();
    monitor.tick(start, |_, event| {
        seen.extend(crate::support::bytes_of(&event))
    });

    let deny = DenyRead::new(&path);
    append(&path, b"two\n");
    let reports = monitor.tick(start + ms(500), |_, _| {});
    assert_eq!(
        reports[0].status,
        SourceStatus::Disconnected { failures: 1 }
    );

    // A retry while still unreachable is one more attempt, then gives up.
    monitor.retry(id(1), start + ms(600));
    assert_eq!(monitor.next_due(), Some(start + ms(600)));
    let reports = monitor.tick(start + ms(600), |_, _| {});
    assert_eq!(
        reports[0].status,
        SourceStatus::Disconnected { failures: 2 }
    );

    drop(deny);
    append(&path, b"three\n");
    monitor.retry(id(1), start + ms(700));
    let reports = monitor.tick(start + ms(700), |_, event| {
        seen.extend(crate::support::bytes_of(&event));
    });
    assert!(reports[0].result.is_ok(), "{:?}", reports[0].result);
    assert_eq!(reports[0].status, SourceStatus::Connected);
    assert_eq!(seen, b"one\ntwo\nthree\n");
}

#[test]
fn healthy_sources_keep_their_schedule_while_another_fails() {
    let dir = TempDir::new("healthy");
    let broken = dir.file("broken.log", b"x\n");
    let healthy = dir.file("healthy.log", b"a\n");
    let start = Instant::now();
    let mut monitor = monitor();
    monitor.add(id(1), follow(&broken), start);
    monitor.add(id(2), follow(&healthy), start);
    monitor.tick(start, |_, _| {});

    let _deny = DenyRead::new(&broken);
    append(&healthy, b"b\n");
    let mut seen = Vec::new();
    let reports = monitor.tick(start + ms(100), |source, event| {
        if source == id(2) {
            seen.extend(crate::support::bytes_of(&event));
        }
    });
    assert_eq!(reports.len(), 2);
    assert_eq!(
        monitor.status(id(1)),
        Some(SourceStatus::Retrying { failures: 1 })
    );
    assert_eq!(monitor.status(id(2)), Some(SourceStatus::Connected));
    assert_eq!(seen, b"b\n");
    // The healthy source is next due at its poll interval, long before the
    // broken one's retry.
    assert_eq!(monitor.next_due(), Some(start + ms(200)));
}

#[test]
fn at_most_one_retry_attempt_is_made_per_tick() {
    let dir = TempDir::new("one-per-tick");
    let first = dir.file("first.log", b"x\n");
    let second = dir.file("second.log", b"y\n");
    let start = Instant::now();
    let mut monitor = monitor();
    monitor.add(id(1), follow(&first), start);
    monitor.add(id(2), follow(&second), start);
    monitor.tick(start, |_, _| {});

    let _deny_first = DenyRead::new(&first);
    let _deny_second = DenyRead::new(&second);
    // Both fail on their regular poll and become due for a retry at 1.1 s.
    monitor.tick(start + ms(100), |_, _| {});
    let late = start + ms(5000);
    let reports = monitor.tick(late, |_, _| {});
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert_eq!(reports[0].source, id(1));
    let reports = monitor.tick(late, |_, _| {});
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].source, id(2));
}

#[test]
fn a_tick_never_waits_for_a_retry() {
    let dir = TempDir::new("no-wait");
    let path = dir.file("app.log", b"x\n");
    let start = Instant::now();
    let mut monitor = monitor();
    monitor.add(id(1), follow(&path), start);
    monitor.tick(start, |_, _| {});
    let _deny = DenyRead::new(&path);
    let began = Instant::now();
    for step in 1..=20 {
        monitor.tick(start + ms(100 * step), |_, _| {});
    }
    // Twenty ticks, one failing attempt among them: far below one retry
    // delay, so nothing slept.
    assert!(
        began.elapsed() < Duration::from_secs(1),
        "{:?}",
        began.elapsed()
    );
}

#[test]
fn notifications_do_not_hasten_a_failing_source() {
    let dir = TempDir::new("notify");
    let path = dir.file("app.log", b"x\n");
    let start = Instant::now();
    let mut monitor = monitor();
    monitor.add(id(1), follow(&path), start);
    monitor.tick(start, |_, _| {});
    let _deny = DenyRead::new(&path);
    monitor.tick(start + ms(100), |_, _| {});
    let retry_at = start + ms(1100);
    assert_eq!(monitor.next_due(), Some(retry_at));
    monitor.notify(id(1), start + ms(200));
    monitor.notify_all(start + ms(200));
    assert_eq!(monitor.next_due(), Some(retry_at));
    assert!(monitor.tick(start + ms(200), |_, _| {}).is_empty());
}
