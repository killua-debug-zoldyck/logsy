//! What needs a source that stays opening, workers that are busy or a jump
//! that waits, none of which the public interface can bring about.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use logsy_io::ResetReason;
use logsy_model::SourceId;
use logsy_parser::BuiltinProfile;
use logsy_platform::WalkOptions;

use crate::session::held_session;
use crate::{
    Freshness, JumpNotice, MomentOutcome, ReadingChoice, SourceStage, TabPlace, TaskOutcome,
    TextChange, TimelineFilterChange, TimelineStage, UpdateSignal, ViewId, Workbench,
    WorkbenchConfig,
};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(60);

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

fn some<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("there is none"))
}

fn run(workbench: &mut Workbench, done: impl Fn(&Workbench) -> bool) {
    let started = Instant::now();
    loop {
        workbench.poll();
        if done(workbench) {
            return;
        }
        assert!(started.elapsed() < DEADLINE, "never done");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn frames_for_a_while(workbench: &mut Workbench) {
    for _ in 0..100 {
        workbench.poll();
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn folder() -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let folder = std::env::temp_dir().join(format!(
        "logsy-app-held-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    must(fs::create_dir_all(&folder));
    folder
}

fn start() -> Workbench {
    let signal = Arc::new(UpdateSignal::new(|| {}));
    must(Workbench::start(WorkbenchConfig::default(), signal))
}

fn generic_in_utc() -> ReadingChoice {
    let mut choice = ReadingChoice {
        time_zone: Some("UTC".to_owned()),
        ..ReadingChoice::default()
    };
    choice.set_builtin(Some(BuiltinProfile::GenericText));
    choice
}

const LINE: &str = "2026-03-01 09:15:00.000 INFO a\n";

fn is_followed(workbench: &Workbench, source: SourceId) -> bool {
    let now = workbench.sources.get(&source);
    now.is_some_and(|now| now.indexed_bytes > 0 && now.indexed_bytes == now.source_len)
}

/// A workbench with one log and its built, shown timeline.
struct Built {
    folder: PathBuf,
    workbench: Workbench,
    source: SourceId,
}

impl Built {
    fn new() -> Self {
        let folder = folder();
        let path = folder.join("app.log");
        must(fs::write(&path, LINE.repeat(2)));
        let mut workbench = start();
        must(workbench.session_mut().open(&path));
        let source = workbench.session().sources()[0].id();
        run(&mut workbench, |workbench| is_followed(workbench, source));
        must(workbench.set_reading(source, generic_in_utc()));
        must(workbench.open_timeline());
        run(&mut workbench, |workbench| {
            stage(workbench) == Some(TimelineStage::Built)
        });
        Self {
            folder,
            workbench,
            source,
        }
    }

    /// Keeps both timeline workers busy until the senders are dropped.
    fn hold_workers(&mut self) -> Vec<Sender<()>> {
        let tasks = &mut self.workbench.timelining.tasks;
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
                // Its answer is no business of the timeline.
                tasks.close_view(view);
                release
            })
            .collect()
    }

    fn rotate(&mut self) {
        let path = self.folder.join("app.log");
        must(fs::rename(&path, path.with_extension("old")));
        must(fs::write(&path, LINE));
        let source = self.source;
        let before = some(self.generation());
        let started = Instant::now();
        while self.generation() == Some(before) || !is_followed(&self.workbench, source) {
            assert!(started.elapsed() < DEADLINE, "never rotated");
            self.workbench.poll();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn generation(&self) -> Option<logsy_model::FileGeneration> {
        let source = self.workbench.session().source(self.source)?;
        source.file().map(|file| file.generation)
    }

    fn end(self) {
        self.workbench.shutdown();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn stage(workbench: &Workbench) -> Option<TimelineStage> {
    workbench.timeline().map(|one| one.stage().clone())
}

fn hide_everything() -> TimelineFilterChange {
    TimelineFilterChange {
        sources: Some(BTreeSet::new()),
        time: None,
        severity: None,
        text: TextChange::Keep,
    }
}

#[test]
fn a_refused_build_is_not_replaced_by_the_answer_of_the_one_before() {
    let mut built = Built::new();
    let held = built.hold_workers();
    // Each one stays in the queue, which holds four.
    for _ in 0..4 {
        built.workbench.build_timeline_now();
        assert_eq!(stage(&built.workbench), Some(TimelineStage::Building));
    }
    built.workbench.set_timeline_filter(hide_everything());
    let refused = stage(&built.workbench);
    assert!(
        matches!(refused, Some(TimelineStage::Failed(_))),
        "{refused:?}"
    );
    drop(held);
    frames_for_a_while(&mut built.workbench);
    assert_eq!(stage(&built.workbench), refused);
    built.end();
}

#[test]
fn a_file_replaced_while_its_timeline_is_built_is_said_and_not_jumped_to() {
    let mut built = Built::new();
    let held = built.hold_workers();
    built.workbench.build_timeline_now();
    built.rotate();
    drop(held);
    run(&mut built.workbench, |workbench| {
        stage(workbench) == Some(TimelineStage::Built)
    });
    let source = built.source;
    let freshness = some(built.workbench.timeline()).freshness(source);
    assert_eq!(freshness, Freshness::Replaced);
    built.workbench.go_to_entry(0);
    let notice = built.workbench.take_jump_notice();
    assert!(matches!(notice, Some(JumpNotice::Stale(_))), "{notice:?}");
    built.end();
}

#[test]
fn a_jump_that_waited_while_the_file_was_replaced_is_refused() {
    let mut built = Built::new();
    let timeline = some(built.workbench.timeline());
    let entry = some(some(timeline.timeline()).entry(0).copied());
    let generation = some(built.generation());
    let old = must(entry.event_in(generation));
    built.rotate();
    let tab = built.workbench.session().tabs()[0].id();
    built.workbench.session_mut().activate(tab);
    // As if the rows were still to come when the file was replaced.
    built.workbench.jumping.going_to = Some((tab, old, super::event_jump::JumpFrom::Timeline));
    built.workbench.poll();
    built.workbench.poll();
    let notice = built.workbench.take_jump_notice();
    assert!(matches!(notice, Some(JumpNotice::Stale(_))), "{notice:?}");
    let view = some(built.workbench.view());
    assert_eq!(view.selection(), None);
    built.end();
}

#[test]
fn texts_asked_for_before_a_rebuild_are_not_taken_for_the_new_rows() {
    let mut built = Built::new();
    let held = built.hold_workers();
    built.workbench.read_timeline(0..2);
    built.workbench.build_timeline_now();
    drop(held);
    run(&mut built.workbench, |workbench| {
        stage(workbench) == Some(TimelineStage::Built)
    });
    frames_for_a_while(&mut built.workbench);
    assert_eq!(some(built.workbench.timeline()).text(0), None);
    built.end();
}

#[test]
fn a_shown_timeline_waits_for_every_source_with_a_profile() {
    let folder = folder();
    must(fs::create_dir_all(folder.join("held")));
    must(fs::write(folder.join("held/one.log"), "x\n"));
    let file = folder.join("app.log");
    must(fs::write(&file, LINE));
    let mut workbench = start();
    let (session, release) = must(held_session());
    workbench.session = session;
    let held = folder.join("held");
    must(
        workbench
            .session_mut()
            .open_folder(&held, WalkOptions::default()),
    );
    must(workbench.session_mut().open(&file));
    let ids: Vec<_> = workbench
        .session()
        .sources()
        .iter()
        .map(|s| s.id())
        .collect();
    for source in &ids {
        must(workbench.set_reading(*source, generic_in_utc()));
    }
    let is_open = |workbench: &Workbench| {
        let sources = workbench.session().sources();
        sources
            .iter()
            .any(|s| matches!(s.stage(), SourceStage::Open(_)))
    };
    run(&mut workbench, is_open);

    must(workbench.open_timeline());
    for _ in 0..50 {
        workbench.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(stage(&workbench), Some(TimelineStage::Waiting));

    drop(release);
    run(&mut workbench, |workbench| {
        stage(workbench) == Some(TimelineStage::Built)
    });
    workbench.shutdown();
    let _ = fs::remove_dir_all(&folder);
}

/// The view of a source can be on a newer generation of its file than the
/// moment was worked out with: it refuses the line.
#[test]
fn a_view_that_refuses_the_line_is_said_to_be_stale_and_is_left_alone() {
    let mut built = Built::new();
    let path = built.folder.join("other.log");
    must(fs::write(&path, LINE));
    let tab = must(built.workbench.session_mut().open(&path));
    let other = some(
        built
            .workbench
            .session()
            .tab(tab)
            .and_then(|tab| tab.source()),
    );
    run(&mut built.workbench, |workbench| {
        is_followed(workbench, other)
    });
    must(built.workbench.set_reading(other, generic_in_utc()));
    built.workbench.build_timeline_now();
    run(&mut built.workbench, |workbench| {
        stage(workbench) == Some(TimelineStage::Built)
    });
    let row = {
        let timeline = some(built.workbench.timeline().and_then(|one| one.timeline()));
        let source = built.source;
        some((0..timeline.len()).find(|row| {
            let entry = timeline.entry(*row);
            entry.is_some_and(|one| one.event().provenance().source() == source)
        }))
    };
    let source_tab = some(built.workbench.session.source_tab_mut(tab));
    let TabPlace::Ready { follow, .. } = source_tab.place_mut() else {
        panic!("not open");
    };
    let newer = must(follow.generation().checked_next());
    follow.reset(newer, ResetReason::Replaced);
    built.workbench.show_moment(row);
    let moment = some(built.workbench.timeline().and_then(|one| one.moment()));
    let outcomes: Vec<_> = moment.answers.iter().map(|one| &one.outcome).collect();
    assert_eq!(outcomes, [&MomentOutcome::Stale]);
    let source_tab = some(built.workbench.session.source_tab_mut(tab));
    let TabPlace::Ready { follow, selection } = source_tab.place_mut() else {
        panic!("not open");
    };
    assert!(follow.is_following());
    assert_eq!(*selection, None);
    built.end();
}
