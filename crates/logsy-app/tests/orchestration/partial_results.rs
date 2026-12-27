//! Partial results: delivered in order before the final outcome, never
//! dropped, and discarded once their request is replaced.

use std::ops::ControlFlow;
use std::time::Duration;

use logsy_app::{TaskOutcome, UpdateKind};
use logsy_model::SourceId;
use logsy_search::{
    CaseSensitivity, LiteralPattern, Matcher, Query, ResultCap, SearchConfig, SearchOutcome,
    SearchResults, SourceMatch, search_path,
};

use crate::support::{drain_for, gate, must, orchestrator, poll_until_finished, view};

#[test]
fn partial_results_arrive_in_order_before_the_outcome() {
    let mut tasks = orchestrator::<u32>(1, 4, 2);
    must(
        tasks.submit(view(1), |context| {
            for batch in 1..=5 {
                context.send_partial(batch);
            }
            TaskOutcome::Completed(0)
        }),
        "submit",
    );

    let seen = poll_until_finished(&mut tasks, view(1));

    let kinds: Vec<_> = seen.into_iter().map(|update| update.kind).collect();
    assert_eq!(
        kinds,
        vec![
            UpdateKind::Partial(1),
            UpdateKind::Partial(2),
            UpdateKind::Partial(3),
            UpdateKind::Partial(4),
            UpdateKind::Partial(5),
            UpdateKind::Finished(TaskOutcome::Completed(0)),
        ],
        "none dropped although the update queue holds only two"
    );
}

#[test]
fn partial_results_of_a_replaced_request_are_discarded() {
    let mut tasks = orchestrator::<u32>(2, 4, 16);
    let (started_tx, started_rx) = gate();
    let (release_tx, release_rx) = gate();
    let old = must(
        tasks.submit(view(1), move |context| {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            context.send_partial(99);
            TaskOutcome::Cancelled
        }),
        "old",
    );
    started_rx.recv().unwrap();
    let new = must(
        tasks.submit(view(1), |context| {
            context.send_partial(1);
            TaskOutcome::Completed(2)
        }),
        "new",
    );

    let mut seen = poll_until_finished(&mut tasks, view(1));
    release_tx.send(()).unwrap();
    seen.extend(drain_for(&mut tasks, Duration::from_millis(200)));

    assert!(
        seen.iter()
            .all(|update| update.epoch == new && update.epoch != old)
    );
    let kinds: Vec<_> = seen.into_iter().map(|update| update.kind).collect();
    assert_eq!(
        kinds,
        vec![
            UpdateKind::Partial(1),
            UpdateKind::Finished(TaskOutcome::Completed(2))
        ]
    );
}

#[test]
fn a_search_streams_batches_that_add_up_to_the_capped_results() {
    const BATCH: usize = 1000;
    let path = std::env::temp_dir().join(format!("logsy-app-partial-{}.log", std::process::id()));
    must(
        std::fs::write(&path, "a hit b hit\n".repeat(10_000)),
        "write",
    );
    let mut tasks = orchestrator::<Vec<SourceMatch>>(1, 4, 4);
    let task_path = path.clone();
    must(
        tasks.submit(view(1), move |context| {
            let matcher = must(
                Matcher::literal(&LiteralPattern {
                    text: "hit".to_owned(),
                    case: CaseSensitivity::Sensitive,
                    whole_word: false,
                }),
                "compile",
            );
            let mut batch = Vec::with_capacity(BATCH);
            let outcome = search_path(
                &task_path,
                &Query::from(matcher),
                &SearchConfig::default(),
                context.cancellation_token(),
                &mut |found| {
                    batch.push(SourceMatch {
                        source: SourceId::from_raw(1),
                        found,
                    });
                    if batch.len() == BATCH {
                        context.send_partial(std::mem::take(&mut batch));
                    }
                    ControlFlow::Continue(())
                },
            );
            match outcome {
                Ok(SearchOutcome::Complete(_)) => TaskOutcome::Completed(batch),
                _ => TaskOutcome::Cancelled,
            }
        }),
        "submit",
    );

    let seen = poll_until_finished(&mut tasks, view(1));
    let _ = std::fs::remove_file(&path);

    let mut results = SearchResults::new(must(ResultCap::new(15_000), "cap"));
    let mut partials = 0;
    for update in seen {
        let batch = match update.kind {
            UpdateKind::Partial(batch) => {
                partials += 1;
                batch
            }
            UpdateKind::Finished(TaskOutcome::Completed(rest)) => rest,
            other => panic!("unexpected {other:?}"),
        };
        for entry in batch {
            results.insert(entry);
        }
    }
    assert_eq!(partials, 20, "results arrived progressively");
    assert_eq!(results.total(), 20_000);
    assert_eq!(results.shown(), 15_000);
    assert!(results.notice().is_some());
}
