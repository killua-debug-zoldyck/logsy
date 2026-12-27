use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use logsy_app::{Progress, TaskOutcome, UpdateKind};

use crate::support::{DEADLINE, must, orchestrator, poll_until_finished, view};

#[test]
fn progress_is_delivered_in_order_before_the_result() {
    let mut tasks = orchestrator::<()>(1, 4, 64);

    must(
        tasks.submit(view(1), |context| {
            for completed in 1..=3 {
                context.report_progress(Progress {
                    completed,
                    total: Some(3),
                });
            }
            TaskOutcome::Completed(())
        }),
        "submit",
    );

    let kinds: Vec<_> = poll_until_finished(&mut tasks, view(1))
        .into_iter()
        .map(|update| update.kind)
        .collect();
    assert!(matches!(
        kinds.as_slice(),
        [
            UpdateKind::Progress(Progress {
                completed: 1,
                total: Some(3)
            }),
            UpdateKind::Progress(Progress {
                completed: 2,
                total: Some(3)
            }),
            UpdateKind::Progress(Progress {
                completed: 3,
                total: Some(3)
            }),
            UpdateKind::Finished(TaskOutcome::Completed(())),
        ]
    ));
}

#[test]
fn reporting_progress_never_blocks_when_nobody_reads() {
    let mut tasks = orchestrator::<()>(1, 4, 2);
    let body_returned = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&body_returned);

    must(
        tasks.submit(view(1), move |context| {
            for completed in 0..10_000 {
                context.report_progress(Progress {
                    completed,
                    total: None,
                });
            }
            flag.store(true, Ordering::SeqCst);
            TaskOutcome::Completed(())
        }),
        "submit",
    );

    let started = Instant::now();
    while !body_returned.load(Ordering::SeqCst) {
        assert!(
            started.elapsed() < DEADLINE,
            "progress reporting blocked the task"
        );
        std::thread::yield_now();
    }
    let updates = poll_until_finished(&mut tasks, view(1));
    assert!(
        updates.len() <= 3,
        "at most the queue capacity plus the result: {}",
        updates.len()
    );
}
