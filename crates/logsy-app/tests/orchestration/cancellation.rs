use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use logsy_app::TaskOutcome;

use crate::support::{gate, must, orchestrator, outcome, poll_until_finished, view};

/// A cooperative task: checks for cancellation every millisecond.
fn cooperative(context: &logsy_app::TaskContext<()>) -> TaskOutcome<()> {
    loop {
        if context.is_cancelled() {
            return TaskOutcome::Cancelled;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn cancelling_a_view_stops_its_cooperative_task_promptly() {
    let mut tasks = orchestrator::<()>(1, 4, 16);
    let (started_tx, started_rx) = gate();
    must(
        tasks.submit(view(1), move |context| {
            started_tx.send(()).unwrap();
            cooperative(context)
        }),
        "submit",
    );
    started_rx.recv().unwrap();

    let cancelled_at = Instant::now();
    tasks.cancel(view(1));
    let result = outcome(poll_until_finished(&mut tasks, view(1)));

    assert!(matches!(result, TaskOutcome::Cancelled));
    // ADR 0002: latency is bounded by the task's check interval (1 ms here);
    // the bound below only allows for scheduling on a loaded runner.
    assert!(
        cancelled_at.elapsed() < Duration::from_secs(1),
        "took {:?}",
        cancelled_at.elapsed()
    );
}

#[test]
fn a_task_cancelled_before_it_starts_never_runs() {
    let mut tasks = orchestrator::<()>(1, 4, 16);
    let (started_tx, started_rx) = gate();
    let (release_tx, release_rx) = gate();
    must(
        tasks.submit(view(1), move |_| {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            TaskOutcome::Completed(())
        }),
        "blocker",
    );
    started_rx.recv().unwrap();
    let ran = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&ran);
    must(
        tasks.submit(view(2), move |_| {
            flag.store(true, Ordering::SeqCst);
            TaskOutcome::Completed(())
        }),
        "queued",
    );

    tasks.cancel(view(2));
    release_tx.send(()).unwrap();
    let result = outcome(poll_until_finished(&mut tasks, view(2)));

    assert!(matches!(result, TaskOutcome::Cancelled));
    assert!(!ran.load(Ordering::SeqCst), "a cancelled task must not run");
}

#[test]
fn a_new_request_for_a_view_cancels_the_previous_one() {
    let mut tasks = orchestrator::<()>(2, 4, 16);
    let (started_tx, started_rx) = gate();
    let observed = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&observed);
    must(
        tasks.submit(view(1), move |context| {
            started_tx.send(()).unwrap();
            let result = cooperative(context);
            flag.store(true, Ordering::SeqCst);
            result
        }),
        "first",
    );
    started_rx.recv().unwrap();

    must(
        tasks.submit(view(1), |_| TaskOutcome::Completed(())),
        "replacement",
    );
    poll_until_finished(&mut tasks, view(1));

    let started = Instant::now();
    while !observed.load(Ordering::SeqCst) {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "previous task was not cancelled"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn cancelling_an_unknown_view_does_nothing() {
    let mut tasks = orchestrator::<()>(1, 4, 16);
    tasks.cancel(view(99));
    tasks.close_view(view(99));
}
