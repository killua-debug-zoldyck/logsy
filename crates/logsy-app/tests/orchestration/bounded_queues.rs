use logsy_app::{OrchestratorError, TaskOutcome};

use crate::support::{gate, must, orchestrator, poll_until_finished, view};

#[test]
fn submissions_beyond_the_task_queue_capacity_are_refused() {
    let mut tasks = orchestrator::<()>(1, 1, 16);
    let (started_tx, started_rx) = gate();
    let (release_tx, release_rx) = gate();

    must(
        tasks.submit(view(1), move |_| {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            TaskOutcome::Completed(())
        }),
        "running task",
    );
    started_rx.recv().unwrap();
    must(
        tasks.submit(view(2), |_| TaskOutcome::Completed(())),
        "queued task",
    );

    let refused = tasks.submit(view(3), |_| TaskOutcome::Completed(()));

    assert!(
        matches!(refused, Err(OrchestratorError::QueueFull)),
        "got {refused:?}"
    );
    release_tx.send(()).unwrap();
    poll_until_finished(&mut tasks, view(2));
}

#[test]
fn a_refused_submission_leaves_the_view_unchanged() {
    let mut tasks = orchestrator::<&'static str>(1, 1, 16);
    let (started_tx, started_rx) = gate();
    let (release_tx, release_rx) = gate();

    must(
        tasks.submit(view(1), move |_| {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            TaskOutcome::Completed("blocker")
        }),
        "running task",
    );
    started_rx.recv().unwrap();
    must(
        tasks.submit(view(2), |_| TaskOutcome::Completed("kept")),
        "queued task",
    );

    assert!(
        tasks
            .submit(view(2), |_| TaskOutcome::Completed("refused"))
            .is_err()
    );
    release_tx.send(()).unwrap();

    let result = crate::support::outcome(poll_until_finished(&mut tasks, view(2)));
    assert!(
        matches!(result, TaskOutcome::Completed("kept")),
        "the earlier request still counts"
    );
}
