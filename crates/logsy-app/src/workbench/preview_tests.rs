//! What needs busy preview workers, which the public interface cannot bring
//! about.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use logsy_model::{ByteOffset, SourceId};
use logsy_parser::BuiltinProfile;

use super::previewing::VIEW;

use crate::{
    OrchestratorError, PreviewFrom, PreviewStage, ReadingChoice, Selection, SourceStage, TabPlace,
    TaskOutcome, UpdateSignal, ViewId, Workbench, WorkbenchConfig,
};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(60);

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A workbench with one open log.
struct Opened {
    folder: PathBuf,
    workbench: Workbench,
    source: SourceId,
}

impl Opened {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-app-preview-held-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir_all(&folder));
        let path = folder.join("app.log");
        must(fs::write(&path, "2026-03-01 09:15:00.000 INFO a\n"));
        let signal = Arc::new(UpdateSignal::new(|| {}));
        let mut workbench = must(Workbench::start(WorkbenchConfig::default(), signal));
        must(workbench.session_mut().open(&path));
        let source = workbench.session().sources()[0].id();
        let mut opened = Self {
            folder,
            workbench,
            source,
        };
        opened.run(|workbench| {
            let stage = workbench.session().source(source).map(|one| one.stage());
            matches!(stage, Some(SourceStage::Open(_)))
        });
        opened
    }

    fn run(&mut self, done: impl Fn(&Workbench) -> bool) {
        let started = Instant::now();
        loop {
            self.workbench.poll();
            if done(&self.workbench) {
                return;
            }
            assert!(started.elapsed() < DEADLINE, "never done");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Keeps both preview workers busy until the senders are dropped.
    fn hold_workers(&mut self) -> Vec<Sender<()>> {
        let tasks = &mut self.workbench.previewing.tasks;
        [7, 8]
            .map(ViewId::from_raw)
            .into_iter()
            .map(|view| {
                let (release, released) = channel::<()>();
                let (started, has_started) = channel::<()>();
                must(tasks.submit(view, move |_| {
                    let _ = started.send(());
                    let _ = released.recv_timeout(DEADLINE);
                    TaskOutcome::Cancelled
                }));
                must(has_started.recv_timeout(DEADLINE));
                tasks.close_view(view);
                release
            })
            .collect()
    }

    fn preview(&mut self, year: i32) {
        let mut choice = ReadingChoice {
            reference_year: Some(year),
            ..ReadingChoice::default()
        };
        choice.set_builtin(Some(BuiltinProfile::GenericText));
        self.workbench
            .preview(self.source, &choice, PreviewFrom::Start);
    }

    fn stage(&self) -> Option<PreviewStage> {
        let preview = self.workbench.preview_state();
        preview.map(|preview| preview.stage.clone())
    }

    fn frames_for_a_while(&mut self) {
        for _ in 0..100 {
            self.workbench.poll();
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn a_refused_preview_is_not_replaced_by_the_answer_of_the_one_before() {
    let mut opened = Opened::new();
    let held = opened.hold_workers();
    opened.preview(2000);
    assert_eq!(opened.stage(), Some(PreviewStage::Reading));
    // Until there is no room for another task.
    let tasks = &mut opened.workbench.previewing.tasks;
    for view in 100.. {
        match tasks.submit(ViewId::from_raw(view), |_| TaskOutcome::Cancelled) {
            Ok(_) => tasks.close_view(ViewId::from_raw(view)),
            Err(error) => {
                assert!(matches!(error, OrchestratorError::QueueFull));
                break;
            }
        }
    }
    opened.preview(2001);
    let refused = Some(PreviewStage::Failed(
        "Logsy is busy reading; try again".to_owned(),
    ));
    assert_eq!(opened.stage(), refused);
    drop(held);
    opened.frames_for_a_while();
    assert_eq!(opened.stage(), refused);
}

#[test]
fn a_file_that_is_still_being_opened_says_so() {
    let mut opened = Opened::new();
    let path = opened.folder.join("late.log");
    must(fs::write(&path, "a\n"));
    // Not polled, so the answer of the task that opens it is not taken over.
    must(opened.workbench.session_mut().open(&path));
    opened.source = opened.workbench.session().sources()[1].id();
    opened.preview(2000);
    assert_eq!(
        opened.stage(),
        Some(PreviewStage::Failed(
            "the file is still being opened".to_owned()
        ))
    );
}

#[test]
fn a_preview_that_panics_ends_in_an_error() {
    let mut opened = Opened::new();
    opened.preview(2000);
    // In the place of the running task, as one that fails inside.
    must(opened.workbench.previewing.tasks.submit(VIEW, |_| {
        panic!("made by the test");
    }));
    opened.run(|workbench| {
        let preview = workbench.preview_state();
        preview.is_some_and(|preview| preview.stage != PreviewStage::Reading)
    });
    let why = "Logsy failed while it previewed the file; the console has the details";
    assert_eq!(opened.stage(), Some(PreviewStage::Failed(why.to_owned())));
}

#[test]
fn a_marked_file_that_is_not_indexed_yet_says_so() {
    let mut opened = Opened::new();
    let source = opened.source;
    opened.run(|workbench| workbench.sources.contains_key(&source));
    let file = opened.workbench.session().source(source);
    let generation = file.and_then(|one| one.file()).map(|file| file.generation);
    let at = ByteOffset::new(0);
    let tab = opened.workbench.session().tabs()[0].id();
    let selection = generation.map(|generation| Selection::new(source, generation, at, at));
    let tab = opened.workbench.session_mut().source_tab_mut(tab);
    match tab.map(|tab| tab.place_mut()) {
        Some(TabPlace::Ready {
            selection: place, ..
        }) => *place = selection,
        _ => panic!("the tab is not ready"),
    }
    // As before the follower's first news.
    opened.workbench.sources.clear();
    let choice = ReadingChoice {
        profile: Some(BuiltinProfile::GenericText.text().to_owned()),
        ..ReadingChoice::default()
    };
    opened
        .workbench
        .preview(source, &choice, PreviewFrom::Marked);
    let why = "the file is not indexed yet; try again in a moment";
    assert_eq!(opened.stage(), Some(PreviewStage::Failed(why.to_owned())));
}

#[test]
fn a_tab_is_kept_once_in_the_order_of_showing_and_a_closed_one_not_at_all() {
    let mut opened = Opened::new();
    let first = opened.workbench.session().tabs()[0].id();
    let second = must(opened.workbench.session_mut().another_tab(first));
    let Some(second) = second else {
        panic!("there is no second tab");
    };
    for tab in [first, second, first] {
        opened.workbench.session_mut().activate(tab);
        opened.workbench.poll();
    }
    assert_eq!(opened.workbench.previewing.shown, [second, first]);
    opened.workbench.session_mut().close(second);
    opened.workbench.poll();
    assert_eq!(opened.workbench.previewing.shown, [first]);
}
