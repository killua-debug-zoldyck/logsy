use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use logsy_app::{
    CheckOutcome, Orchestrator, OrchestratorConfig, RecentFileStatus, TaskOutcome, UpdateKind,
    ViewId, check_recent_files,
};
use logsy_model::CancellationToken;
use logsy_platform::{OpenFailure, RecentFiles};

use crate::support::{DenyReading, Folder, must};

fn recent(paths: &[&Path]) -> RecentFiles {
    let mut recent = RecentFiles::default();
    for path in paths {
        must(recent.used(path));
    }
    recent
}

#[test]
fn every_file_is_reported_once_with_what_is_wrong() {
    let folder = Folder::new();
    let good = folder.file("good.log", "one\n");
    let denied = folder.file("denied.log", "two\n");
    let gone = folder.0.join("gone.log");
    let deny = DenyReading::new(&denied);
    let mut seen = Vec::new();

    let outcome = check_recent_files(
        &recent(&[&good, &denied, &gone, &folder.0]),
        &CancellationToken::new(),
        |status| seen.push((status.path, status.unavailable)),
    );

    drop(deny);
    assert_eq!(outcome, CheckOutcome::Completed);
    // One volume is checked in the order of the list.
    let expected = [
        (folder.0.clone(), Some(OpenFailure::IsDirectory)),
        (gone, Some(OpenFailure::NotFound)),
        (denied, Some(OpenFailure::AccessDenied)),
        (good.clone(), None),
    ];
    assert_eq!(seen, expected);
    assert_eq!(must(fs::read_to_string(&good)), "one\n");
}

#[test]
fn a_cancelled_check_looks_at_nothing() {
    let folder = Folder::new();
    let good = folder.file("good.log", "one\n");
    let cancel = CancellationToken::new();
    cancel.cancel();
    let outcome = check_recent_files(&recent(&[&good]), &cancel, |status| {
        panic!("{status:?} was reported");
    });
    assert_eq!(outcome, CheckOutcome::Cancelled);
}

#[test]
fn it_runs_as_a_task_that_reports_each_file_as_it_is_known() {
    let folder = Folder::new();
    let good = folder.file("good.log", "one\n");
    let list = recent(&[&good, &folder.0.join("gone.log")]);
    let mut orchestrator: Orchestrator<Option<RecentFileStatus>> =
        must(Orchestrator::start(OrchestratorConfig::default()));
    must(orchestrator.submit(ViewId::from_raw(1), move |context| {
        let outcome = check_recent_files(&list, context.cancellation_token(), |status| {
            context.send_partial(Some(status));
        });
        match outcome {
            CheckOutcome::Completed => TaskOutcome::Completed(None),
            CheckOutcome::Cancelled => TaskOutcome::Cancelled,
        }
    }));

    let started = Instant::now();
    let mut reported = 0;
    loop {
        assert!(started.elapsed() < Duration::from_secs(10), "stuck");
        match orchestrator.try_next_update().map(|update| update.kind) {
            Some(UpdateKind::Partial(Some(_))) => reported += 1,
            Some(UpdateKind::Finished(outcome)) => {
                assert_eq!(outcome, TaskOutcome::Completed(None));
                break;
            }
            _ => std::thread::sleep(Duration::from_millis(1)),
        }
    }
    assert_eq!(reported, 2);
}
