use logsy_app::{TaskOutcome, UpdateKind};

use crate::support::{must, orchestrator, outcome, poll_until, poll_until_finished, view};

#[test]
fn a_task_result_is_delivered_with_its_view_and_epoch() {
    let mut tasks = orchestrator::<u32>(2, 4, 16);

    let epoch = must(
        tasks.submit(view(1), |_| TaskOutcome::Completed(42)),
        "submit",
    );
    let updates = poll_until_finished(&mut tasks, view(1));

    let last = updates.last().unwrap();
    assert_eq!(last.view, view(1));
    assert_eq!(last.epoch, epoch);
    assert!(matches!(
        last.kind,
        UpdateKind::Finished(TaskOutcome::Completed(42))
    ));
}

#[test]
fn tasks_for_different_views_are_independent() {
    let mut tasks = orchestrator::<&'static str>(2, 4, 16);

    must(
        tasks.submit(view(1), |_| TaskOutcome::Completed("one")),
        "submit 1",
    );
    must(
        tasks.submit(view(2), |_| TaskOutcome::Completed("two")),
        "submit 2",
    );

    let mut finished = Vec::new();
    poll_until(&mut tasks, |update| {
        if let UpdateKind::Finished(TaskOutcome::Completed(value)) = update.kind {
            finished.push((update.view, value));
        }
        finished.len() == 2
    });
    finished.sort();
    assert_eq!(finished, vec![(view(1), "one"), (view(2), "two")]);
}

#[test]
fn epochs_increase_with_every_submission() {
    let mut tasks = orchestrator::<()>(1, 8, 16);

    let first = must(
        tasks.submit(view(1), |_| TaskOutcome::Completed(())),
        "first",
    );
    let second = must(
        tasks.submit(view(2), |_| TaskOutcome::Completed(())),
        "second",
    );
    let third = must(
        tasks.submit(view(1), |_| TaskOutcome::Completed(())),
        "third",
    );

    assert!(
        first < second && second < third,
        "{first:?} {second:?} {third:?}"
    );
}

#[test]
fn the_task_sees_its_own_view_and_epoch() {
    let mut tasks = orchestrator::<(u64, u64)>(1, 4, 16);

    let epoch = must(
        tasks.submit(view(7), |context| {
            TaskOutcome::Completed((context.view().get(), context.epoch().get()))
        }),
        "submit",
    );

    let result = outcome(poll_until_finished(&mut tasks, view(7)));
    assert!(matches!(result, TaskOutcome::Completed((7, e)) if e == epoch.get()));
}
