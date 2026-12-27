use logsy_app::TaskOutcome;

use crate::support::{must, orchestrator, outcome, poll_until_finished, view};

#[test]
fn a_panicking_task_is_reported_and_the_worker_survives() {
    let mut tasks = orchestrator::<u8>(1, 4, 16);

    must(
        tasks.submit(view(1), |_| panic!("task failure under test")),
        "panicking task",
    );
    let result = outcome(poll_until_finished(&mut tasks, view(1)));
    assert!(matches!(result, TaskOutcome::Panicked), "got {result:?}");

    must(
        tasks.submit(view(2), |_| TaskOutcome::Completed(5)),
        "next task",
    );
    let next = outcome(poll_until_finished(&mut tasks, view(2)));
    assert!(
        matches!(next, TaskOutcome::Completed(5)),
        "the single worker still runs tasks"
    );
}
