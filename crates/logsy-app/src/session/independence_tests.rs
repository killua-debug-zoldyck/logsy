//! Files that do not answer, and jobs that fail, through a runner that the
//! test controls.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use logsy_io::ResetReason;
use logsy_model::CancellationToken;
use logsy_platform::WalkOptions;

use super::file_job::{self, FileAnswer, FileJob};
use super::held_session;
use crate::{Progress, Session, SessionConfig, SourceStage, TabId, TabLimit, UpdateSignal};

const DEADLINE: Duration = Duration::from_secs(10);

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("logsy-app-{name}-{}", std::process::id()));
        must(fs::create_dir(&path));
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A session whose jobs run `runner` first. If that gives an answer, the job
/// itself is not done.
fn session(runner: impl Fn(&FileJob) -> Option<FileAnswer> + Send + Sync + 'static) -> Session {
    must(Session::with_runner(
        SessionConfig::default(),
        Arc::new(UpdateSignal::new(|| {})),
        Arc::new(
            move |job, cancel: &CancellationToken, on_progress: &dyn Fn(Progress)| {
                runner(&job).unwrap_or_else(|| file_job::run(job, cancel, on_progress))
            },
        ),
    ))
}

fn is_opening(session: &Session, tab: TabId) -> bool {
    let source = session.tab(tab).and_then(|tab| tab.source());
    source
        .and_then(|source| session.source(source))
        .is_some_and(|source| matches!(source.stage(), SourceStage::Opening))
}

fn poll_until(session: &mut Session, what: &str, done: impl Fn(&Session) -> bool) {
    let started = Instant::now();
    while !done(session) {
        assert!(started.elapsed() < DEADLINE, "never happened: {what}");
        session.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Holds every file below the server `dead` until the sender is used or
/// dropped, and reports each that arrived there.
fn dead_server() -> (Session, Sender<()>, Receiver<PathBuf>) {
    let (release, released) = channel::<()>();
    let (arrived, arrivals) = channel();
    let released = Mutex::new(released);
    let session = session(move |job| {
        let FileJob::Open { path, .. } = job else {
            return None;
        };
        if !path.starts_with(r"\\dead\logs") {
            return Some(FileAnswer::Failed("answered".to_owned()));
        }
        let _ = arrived.send(path.clone());
        let released = released.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = released.recv_timeout(DEADLINE);
        Some(FileAnswer::Failed("the server is back".to_owned()))
    });
    (session, release, arrivals)
}

#[test]
fn a_dead_server_holds_up_only_its_own_files() {
    let (mut session, release, _arrivals) = dead_server();
    // More files than threads, all on the dead server and opened first.
    let dead: Vec<_> = (0..20)
        .map(|n| must(session.open(Path::new(&format!(r"\\dead\logs\{n}.log")))))
        .collect();
    let alive: Vec<_> = [r"C:\a.log", r"\\alive\logs\b.log", r"D:\c.log"]
        .iter()
        .map(|path| must(session.open(Path::new(path))))
        .collect();
    poll_until(&mut session, "the others answer", |session| {
        alive.iter().all(|tab| !is_opening(session, *tab))
    });
    assert!(dead.iter().all(|tab| is_opening(&session, *tab)));
    drop(release);
    poll_until(&mut session, "the server answers", |session| {
        dead.iter().all(|tab| !is_opening(session, *tab))
    });
}

#[test]
fn the_session_answers_while_a_file_does_not() {
    let (mut session, release, arrivals) = dead_server();
    let tab = must(session.open(Path::new(r"\\dead\logs\a.log")));
    must(arrivals.recv_timeout(DEADLINE));
    let started = Instant::now();
    session.poll();
    session.close(tab);
    must(session.reopen_closed());
    session.poll();
    assert!(started.elapsed() < Duration::from_secs(1));
    drop(release);
}

#[test]
fn a_late_file_of_a_closed_source_is_dropped_and_released() {
    let folder = Folder::new("late");
    let logs = folder.0.join("logs");
    must(fs::create_dir_all(&logs));
    let path = logs.join("a.log");
    must(fs::write(&path, "text\n"));

    let (release, released) = channel::<()>();
    let (opened, openings) = channel();
    let released = Mutex::new(released);
    let mut session = session(move |job| {
        let FileJob::Open {
            path,
            choice,
            limits,
            room,
            walk,
        } = job
        else {
            return None;
        };
        let job = FileJob::Open {
            path: path.clone(),
            choice: *choice,
            limits: *limits,
            room: *room,
            walk: walk.clone(),
        };
        let answer = file_job::run(job, &CancellationToken::new(), &|_| {});
        let _ = opened.send(());
        let released = released.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = released.recv_timeout(DEADLINE);
        Some(answer)
    });
    let tab = must(session.open(&path));
    must(openings.recv_timeout(DEADLINE));
    session.close(tab);
    let _ = release.send(());
    let moved = folder.0.join("moved");
    // Windows refuses to rename a folder that holds an open file.
    poll_until(&mut session, "the file is released", |_| {
        fs::rename(&logs, &moved).is_ok()
    });
    assert!(session.sources().is_empty());
    assert_eq!(session.history().iter().count(), 0);
}

#[test]
fn without_evidence_a_reopened_file_counts_as_another_one() {
    let folder = Folder::new("lost");
    let path = folder.0.join("a.log");
    must(fs::write(&path, "text\n"));
    let mut session = session(|job| {
        matches!(job, FileJob::TakeEvidence { .. }).then_some(FileAnswer::Evidence(None))
    });
    let tab = must(session.open(&path));
    poll_until(&mut session, "it opens", |session| {
        !is_opening(session, tab)
    });
    session.close(tab);
    let back = must(session.reopen_closed()).unwrap_or(tab);
    poll_until(&mut session, "it opens again", |session| {
        !is_opening(session, back)
    });
    let file = session.sources()[0].file().cloned();
    let file = file.unwrap_or_else(|| panic!("it did not open"));
    assert_eq!(file.generation.get(), 1);
    assert_eq!(file.changed, Some(ResetReason::Reopened));
}

#[test]
fn the_answer_for_a_tab_that_was_closed_is_not_given_to_its_successor() {
    let (mut session, release, arrivals) = dead_server();
    let path = Path::new(r"\\dead\logs\a.log");
    let tab = must(session.open(path));
    must(arrivals.recv_timeout(DEADLINE));
    session.close(tab);
    let back = must(session.reopen_closed()).unwrap_or(tab);
    // The first task ends; the second one starts only now, and waits.
    let _ = release.send(());
    let started = Instant::now();
    while arrivals.try_recv().is_err() {
        assert!(started.elapsed() < DEADLINE, "the second task never starts");
        session.poll();
        assert!(is_opening(&session, back), "it got the first answer");
    }
    drop(release);
    poll_until(&mut session, "the second answer", |session| {
        !is_opening(session, back)
    });
}

#[test]
fn a_tab_closed_while_it_waits_is_opened_once_when_it_comes_back() {
    let (mut session, release, arrivals) = dead_server();
    // Three files fill what one server may use; the fourth has to wait.
    for name in ["a", "b", "c"] {
        must(session.open(&Path::new(r"\\dead\logs").join(name)));
        must(arrivals.recv_timeout(DEADLINE));
    }
    let last = Path::new(r"\\dead\logs\last");
    let tab = must(session.open(last));
    session.close(tab);
    let back = must(session.reopen_closed()).unwrap_or(tab);
    drop(release);
    poll_until(&mut session, "it was tried", |session| {
        !is_opening(session, back)
    });
    // Time for a second try, which must not come.
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(50) {
        session.poll();
    }
    session.shutdown();
    assert_eq!(arrivals.try_iter().collect::<Vec<_>>(), [last]);
}

#[test]
fn tabs_opened_while_a_folder_is_read_count_against_its_files() {
    let folder = Folder::new("room");
    for name in ["1", "2", "3"] {
        must(fs::write(folder.0.join(name), ""));
    }
    let (release, released) = channel::<()>();
    let (rooms, asked) = channel();
    let released = Mutex::new(released);
    let runner = move |job: FileJob, cancel: &CancellationToken, on_progress: &dyn Fn(Progress)| {
        match &job {
            FileJob::Open { path, room, .. } if path.is_dir() => {
                let _ = rooms.send(*room);
                let released = released.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = released.recv_timeout(DEADLINE);
                file_job::run(job, cancel, on_progress)
            }
            _ => FileAnswer::Failed("not asked for here".to_owned()),
        }
    };
    let config = SessionConfig {
        tabs: must(TabLimit::new(3)),
        ..SessionConfig::default()
    };
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let mut session = must(Session::with_runner(config, signal, Arc::new(runner)));
    let tab = must(session.open(&folder.0));
    assert_eq!(must(asked.recv_timeout(DEADLINE)), 3);
    must(session.open(Path::new(r"C:\other")));
    let _ = release.send(());
    poll_until(&mut session, "the folder is open", |session| {
        !is_opening(session, tab)
    });
    assert_eq!(session.tabs().len(), 3);
    let report = &session.take_folder_reports()[0];
    assert_eq!((report.opened, report.no_room), (2, 1));
}

#[test]
fn a_job_that_panics_is_a_failure_of_its_source_only() {
    let mut session = session(|job| match job {
        FileJob::Open { path, .. } if path.ends_with("bad.log") => panic!("as the test wants"),
        _ => Some(FileAnswer::Failed("answered".to_owned())),
    });
    let bad = must(session.open(Path::new(r"C:\bad.log")));
    let good = must(session.open(Path::new(r"C:\good.log")));
    poll_until(&mut session, "both answer", |session| {
        !is_opening(session, bad) && !is_opening(session, good)
    });
    let SourceStage::Failed { reason } = session.sources()[0].stage() else {
        panic!("it opened");
    };
    assert!(reason.contains("console"), "{reason}");
}

#[test]
fn opening_a_folder_says_how_far_it_is_and_a_cancelled_one_opens_nothing() {
    let folder = Folder::new("progress");
    for name in ["1", "2", "3"] {
        must(fs::write(folder.0.join(name), ""));
    }
    let (mut session, release) = must(held_session());
    let tab = must(session.open_folder(&folder.0, WalkOptions::default()));
    let Some(source) = session.tab(tab).and_then(|tab| tab.source()) else {
        panic!("the folder has no tab");
    };
    let first = Progress {
        completed: 1,
        total: Some(3),
    };
    poll_until(&mut session, "the first file", |session| {
        session.opening_progress(source) == Some(first)
    });
    session.close(tab);
    assert_eq!(session.opening_progress(source), None);
    drop(release);
    // Windows refuses to rename a folder with an open file in it.
    let moved = folder.0.with_extension("moved");
    poll_until(&mut session, "the files are closed", |_| {
        fs::rename(&folder.0, &moved).is_ok()
    });
    must(fs::rename(&moved, &folder.0));
    session.poll();
    assert!(session.tabs().is_empty() && session.sources().is_empty());
    assert!(session.take_folder_reports().is_empty());
}
