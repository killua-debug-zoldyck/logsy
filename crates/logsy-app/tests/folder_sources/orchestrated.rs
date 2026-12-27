//! The whole operation as an orchestrated task: off the caller's thread,
//! with progress, the result delivered, and cancellation by the view.

use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};

use logsy_app::{
    FolderOutcome, Orchestrator, OrchestratorConfig, TaskOutcome, UpdateKind, ViewId, open_folder,
};
use logsy_io::ReadLimits;
use logsy_platform::WalkError;

use crate::support::{Folder, must, names, options};

type Opened = Result<FolderOutcome, WalkError>;

/// Long enough that a correct implementation never reaches it.
const DEADLINE: Duration = Duration::from_secs(10);

fn finish(orchestrator: &mut Orchestrator<Opened>) -> (TaskOutcome<Opened>, usize) {
    let started = Instant::now();
    let mut progress = 0;
    while started.elapsed() < DEADLINE {
        match orchestrator.try_next_update().map(|update| update.kind) {
            Some(UpdateKind::Finished(outcome)) => return (outcome, progress),
            Some(UpdateKind::Progress(_)) => progress += 1,
            Some(UpdateKind::Partial(_)) => {}
            None => thread::sleep(Duration::from_millis(1)),
        }
    }
    panic!("the task did not finish before the deadline");
}

#[test]
fn a_folder_opens_on_a_worker_thread_with_progress() {
    let folder = Folder::new();
    folder.file("a.log", b"one\n");
    folder.file("b.log", b"two\n");
    let mut orchestrator = must(Orchestrator::start(OrchestratorConfig::default()));
    let root = folder.0.clone();
    let caller = thread::current().id();
    let (thread_sender, worker) = channel();

    must(orchestrator.submit(ViewId::from_raw(1), move |context| {
        let _ = thread_sender.send(thread::current().id());
        TaskOutcome::Completed(open_folder(
            &root,
            &options(&["*.log"], false, 100),
            ReadLimits::default(),
            context.cancellation_token(),
            |progress| context.report_progress(progress),
        ))
    }));

    let (outcome, progress) = finish(&mut orchestrator);
    let TaskOutcome::Completed(Ok(FolderOutcome::Completed(opened))) = outcome else {
        panic!("unexpected outcome {outcome:?}");
    };
    assert_eq!(names(&folder, &opened), ["a.log", "b.log"]);
    assert_eq!(progress, 3, "the files found, and each that was opened");
    assert_ne!(must(worker.recv()), caller);
}

#[test]
fn cancelling_the_view_stops_the_task() {
    let folder = Folder::new();
    folder.file("a.log", b"");
    folder.file("b.log", b"");
    let mut orchestrator = must(Orchestrator::start(OrchestratorConfig::default()));
    let root = folder.0.clone();
    let view = ViewId::from_raw(1);
    let (opened_first, first) = channel();
    let (release, released) = channel::<()>();

    must(orchestrator.submit(view, move |context| {
        TaskOutcome::Completed(open_folder(
            &root,
            &options(&[], false, 100),
            ReadLimits::default(),
            context.cancellation_token(),
            |_| {
                let _ = opened_first.send(());
                let _ = released.recv_timeout(DEADLINE);
            },
        ))
    }));
    must(first.recv_timeout(DEADLINE));
    orchestrator.cancel(view);
    must(release.send(()));

    let (outcome, _) = finish(&mut orchestrator);
    assert!(
        matches!(
            outcome,
            TaskOutcome::Completed(Ok(FolderOutcome::Cancelled))
        ),
        "{outcome:?}"
    );
}
