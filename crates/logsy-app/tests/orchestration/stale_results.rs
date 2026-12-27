use std::time::Duration;

use logsy_app::{TaskOutcome, UpdateKind};

use crate::support::{drain_for, gate, must, orchestrator, poll_until_finished, view};

#[test]
fn a_superseded_result_is_never_delivered() {
    let mut tasks = orchestrator::<&'static str>(2, 4, 16);
    let (started_tx, started_rx) = gate();
    let (release_tx, release_rx) = gate();
    // Ignores cancellation on purpose, as a slow or buggy task might.
    let old = must(
        tasks.submit(view(1), move |_| {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            TaskOutcome::Completed("old")
        }),
        "old",
    );
    started_rx.recv().unwrap();
    let new = must(
        tasks.submit(view(1), |_| TaskOutcome::Completed("new")),
        "new",
    );

    let mut seen = poll_until_finished(&mut tasks, view(1));
    release_tx.send(()).unwrap();
    seen.extend(drain_for(&mut tasks, Duration::from_millis(200)));

    assert!(
        seen.iter().all(|update| update.epoch == new),
        "only the new epoch is delivered"
    );
    assert!(seen.iter().all(|update| update.epoch != old));
    let completed: Vec<_> = seen
        .iter()
        .filter_map(|update| match update.kind {
            UpdateKind::Finished(TaskOutcome::Completed(value)) => Some(value),
            _ => None,
        })
        .collect();
    assert_eq!(completed, vec!["new"]);
}

#[test]
fn results_for_a_closed_view_are_discarded() {
    let mut tasks = orchestrator::<&'static str>(1, 4, 16);
    let (started_tx, started_rx) = gate();
    let (release_tx, release_rx) = gate();
    must(
        tasks.submit(view(1), move |_| {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            TaskOutcome::Completed("closed")
        }),
        "submit",
    );
    started_rx.recv().unwrap();

    tasks.close_view(view(1));
    release_tx.send(()).unwrap();

    assert!(drain_for(&mut tasks, Duration::from_millis(200)).is_empty());
}
