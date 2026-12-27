//! Searches run as orchestrated tasks: a replacement query never shows stale
//! results, and cancelling a view stops its search promptly.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use logsy_app::{TaskContext, TaskOutcome, UpdateKind};
use logsy_search::{
    CaseSensitivity, LiteralPattern, Matcher, Query, SearchConfig, SearchOutcome, search_path,
};

use crate::support::{drain_for, gate, must, orchestrator, outcome, poll_until_finished, view};

/// A file of `lines` lines that each contain `ERROR` and `WARN`, removed when
/// dropped.
struct LogFile(PathBuf);

impl LogFile {
    fn new(name: &str, lines: usize) -> Self {
        let path = std::env::temp_dir().join(format!(
            "logsy-app-search-{}-{name}.log",
            std::process::id()
        ));
        must(
            std::fs::write(&path, "x ERROR y WARN z\n".repeat(lines)),
            "write log",
        );
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for LogFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn literal(text: &str) -> Matcher {
    must(
        Matcher::literal(&LiteralPattern {
            text: text.to_owned(),
            case: CaseSensitivity::Sensitive,
            whole_word: false,
        }),
        "compile",
    )
}

/// A search task: counts matches of `text`, calling `on_first_match` once.
fn count_matches(
    path: PathBuf,
    text: &'static str,
    on_first_match: impl FnOnce() + Send + 'static,
) -> impl FnOnce(&TaskContext<(&'static str, u64)>) -> TaskOutcome<(&'static str, u64)> + Send + 'static
{
    move |context| {
        let mut on_first_match = Some(on_first_match);
        let matcher = literal(text);
        let result = search_path(
            &path,
            &Query::from(matcher),
            &SearchConfig::default(),
            context.cancellation_token(),
            &mut |_| {
                if let Some(signal) = on_first_match.take() {
                    signal();
                }
                ControlFlow::Continue(())
            },
        );
        match result {
            Ok(SearchOutcome::Complete(summary)) => TaskOutcome::Completed((text, summary.matches)),
            Ok(SearchOutcome::Cancelled(_)) => TaskOutcome::Cancelled,
            Ok(SearchOutcome::Stopped(_)) | Err(_) => TaskOutcome::Panicked,
        }
    }
}

#[test]
fn a_replacement_query_never_shows_the_old_querys_results() {
    let log = LogFile::new("replace", 400_000);
    let mut tasks = orchestrator::<(&'static str, u64)>(2, 4, 64);
    let (started_tx, started_rx) = gate();
    let (old_ended_tx, old_ended_rx) = channel();

    let old = must(
        tasks.submit(view(1), {
            let job = count_matches(log.path().to_owned(), "ERROR", move || {
                started_tx.send(()).unwrap();
            });
            move |context| {
                let ended = job(context);
                old_ended_tx
                    .send(matches!(ended, TaskOutcome::Cancelled))
                    .unwrap();
                ended
            }
        }),
        "old query",
    );
    started_rx.recv().unwrap();
    let new = must(
        tasks.submit(view(1), count_matches(log.path().to_owned(), "WARN", || {})),
        "replacement query",
    );

    let mut seen = poll_until_finished(&mut tasks, view(1));
    let old_was_cancelled = old_ended_rx.recv_timeout(Duration::from_secs(10)).unwrap();
    seen.extend(drain_for(&mut tasks, Duration::from_millis(200)));

    assert!(old_was_cancelled, "the replaced search stopped early");
    assert!(
        seen.iter()
            .all(|update| update.epoch == new && update.epoch != old)
    );
    let finished: Vec<_> = seen
        .into_iter()
        .filter_map(|update| match update.kind {
            UpdateKind::Finished(outcome) => Some(outcome),
            UpdateKind::Progress(_) | UpdateKind::Partial(_) => None,
        })
        .collect();
    assert_eq!(finished, vec![TaskOutcome::Completed(("WARN", 400_000))]);
}

#[test]
fn cancelling_a_view_stops_its_search_promptly() {
    let log = LogFile::new("cancel", 400_000);
    let mut tasks = orchestrator::<(&'static str, u64)>(1, 4, 16);
    let (started_tx, started_rx) = gate();
    must(
        tasks.submit(
            view(1),
            count_matches(log.path().to_owned(), "ERROR", move || {
                started_tx.send(()).unwrap();
            }),
        ),
        "submit",
    );
    started_rx.recv().unwrap();

    let cancelled_at = Instant::now();
    tasks.cancel(view(1));
    let result = outcome(poll_until_finished(&mut tasks, view(1)));

    assert_eq!(result, TaskOutcome::Cancelled);
    assert!(
        cancelled_at.elapsed() < Duration::from_secs(1),
        "took {:?}",
        cancelled_at.elapsed()
    );
}
