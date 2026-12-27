//! The list of recent files for the screen. Every test has its own place for
//! the stored list; none reads the list of the person who runs it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use logsy_app::{RecentCheck, RecentList, RecentRow, SessionHistory, UpdateSignal};
use logsy_io::EncodingChoice;
use logsy_model::{FileGeneration, SourceId};
use logsy_platform::{
    OpenFailure, RecentFiles, RecentFilesLimit, RecentFilesOrigin, load_recent_files,
    save_recent_files,
};

use crate::support::{Folder, must};

const FIRST: FileGeneration = FileGeneration::FIRST;

/// A folder for the stored list and for logs.
struct Place(Folder);

impl Place {
    fn new() -> Self {
        Self(Folder::new())
    }

    fn file(&self) -> PathBuf {
        self.0.0.join("recent.toml")
    }

    /// Stores a list, the first one being the last used.
    fn store(&self, paths: &[&str]) {
        let mut files = RecentFiles::default();
        for path in paths.iter().rev() {
            must(files.used(Path::new(path)));
        }
        must(save_recent_files(&self.file(), &files));
    }

    /// What is stored now.
    fn stored(&self) -> Vec<String> {
        let loaded = load_recent_files(&self.file(), RecentFilesLimit::default());
        assert!(!matches!(loaded.origin, RecentFilesOrigin::Unusable(_)));
        let paths = loaded.files.iter();
        paths.map(|path| path.display().to_string()).collect()
    }

    fn list(&self) -> RecentList {
        start(Some(self.file()))
    }
}

fn start(place: Option<PathBuf>) -> RecentList {
    let signal = Arc::new(UpdateSignal::new(|| {}));
    must(RecentList::start(place, signal))
}

fn poll_until(list: &mut RecentList, done: impl Fn(&RecentList) -> bool) {
    let started = Instant::now();
    loop {
        list.poll();
        if done(list) {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "never done");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn settle(list: &mut RecentList) {
    poll_until(list, |list| !list.is_busy() && !list.is_checking());
}

fn no_history() -> SessionHistory {
    SessionHistory::default()
}

fn paths(rows: &[RecentRow]) -> Vec<String> {
    rows.iter()
        .map(|row| row.path.display().to_string())
        .collect()
}

fn shown(list: &RecentList) -> Vec<String> {
    paths(&list.rows(&no_history()))
}

#[test]
fn the_stored_list_is_shown_and_the_last_used_file_comes_first() {
    let place = Place::new();
    place.store(&[r"C:\a.log", r"C:\b.log"]);
    let mut list = place.list();
    settle(&mut list);
    assert_eq!(shown(&list), [r"C:\a.log", r"C:\b.log"]);
    list.used(Path::new(r"C:\c.log"));
    list.used(Path::new(r"c:\B.LOG"));
    settle(&mut list);
    let expected = [r"c:\B.LOG", r"C:\c.log", r"C:\a.log"];
    assert_eq!(shown(&list), expected);
    assert_eq!(place.stored(), expected, "stored without closing");
    assert!(list.take_messages().is_empty());
    must(list.shutdown());
    assert_eq!(place.stored(), expected);
}

#[test]
fn what_is_used_before_the_list_is_read_is_added_to_it() {
    let place = Place::new();
    place.store(&[r"C:\a.log", r"C:\b.log"]);
    let mut list = place.list();
    list.used(Path::new(r"C:\c.log"));
    list.remove(Path::new(r"C:\a.log"));
    settle(&mut list);
    assert_eq!(place.stored(), [r"C:\c.log", r"C:\b.log"]);
    // The same when Logsy closes before it was read.
    let mut list = place.list();
    list.used(Path::new(r"C:\d.log"));
    must(list.shutdown());
    let expected = [r"C:\d.log", r"C:\c.log", r"C:\b.log"];
    assert_eq!(place.stored(), expected);
    must(place.list().shutdown());
    assert_eq!(place.stored(), expected, "nothing was used");
}

#[test]
fn closing_stores_what_was_used_last() {
    let place = Place::new();
    for count in 0..30 {
        let mut list = place.list();
        settle(&mut list);
        let used = format!(r"C:\{count}.log");
        list.used(Path::new(&used));
        if count % 3 > 0 {
            // While the task that stores it may run.
            list.poll();
        }
        if count % 3 > 1 {
            list.used(Path::new(r"C:\last.log"));
        }
        must(list.shutdown());
        let expected = if count % 3 > 1 {
            r"C:\last.log"
        } else {
            used.as_str()
        };
        assert_eq!(place.stored()[0], expected);
    }
}

#[test]
fn many_changes_at_once_end_with_the_last_one() {
    let place = Place::new();
    let mut list = place.list();
    for count in 0..500 {
        list.used(Path::new(&format!(r"C:\{count}.log")));
        list.poll();
    }
    settle(&mut list);
    assert_eq!(place.stored(), shown(&list));
    assert_eq!(place.stored()[0], r"C:\499.log");
    assert_eq!(place.stored().len(), 20);
}

#[test]
fn using_the_first_file_again_stores_nothing() {
    let place = Place::new();
    place.store(&[r"C:\a.log"]);
    let mut list = place.list();
    settle(&mut list);
    must(fs::remove_file(place.file()));
    list.used(Path::new(r"C:\A.log"));
    settle(&mut list);
    must(list.shutdown());
    assert!(!place.file().exists());
}

#[test]
fn a_damaged_list_is_said_and_kept_aside() {
    let place = Place::new();
    must(fs::write(place.file(), "schema_version = 99\n"));
    let mut list = place.list();
    settle(&mut list);
    assert!(shown(&list).is_empty());
    let messages = list.take_messages();
    assert_eq!(messages.len(), 1);
    assert!(messages[0].contains("99"), "{messages:?}");
    assert!(messages[0].contains("recent.toml"), "{messages:?}");
    let text = must(fs::read_to_string(place.file()));
    assert_eq!(text, "schema_version = 99\n", "reading changes nothing");

    list.used(Path::new(r"C:\a.log"));
    settle(&mut list);
    let messages = list.take_messages();
    assert_eq!(messages.len(), 1);
    assert!(
        messages[0].contains("recent.toml.corrupt-1"),
        "{messages:?}"
    );
    let kept = must(fs::read_to_string(place.0.0.join("recent.toml.corrupt-1")));
    assert_eq!(kept, "schema_version = 99\n");
    assert_eq!(place.stored(), [r"C:\a.log"]);
}

#[test]
fn a_list_that_cannot_be_stored_is_said_and_tried_again() {
    let place = Place::new();
    // A folder is where the file should be.
    must(fs::create_dir(place.file()));
    let mut list = place.list();
    settle(&mut list);
    assert_eq!(list.take_messages().len(), 1);
    list.used(Path::new(r"C:\a.log"));
    settle(&mut list);
    assert_eq!(list.take_messages().len(), 1);
    assert_eq!(shown(&list), [r"C:\a.log"], "it is still in memory");
    must(fs::remove_dir(place.file()));
    list.used(Path::new(r"C:\b.log"));
    settle(&mut list);
    assert!(list.take_messages().is_empty());
    assert_eq!(place.stored(), [r"C:\b.log", r"C:\a.log"]);
    // At the end it is an error for who closes it.
    must(fs::remove_file(place.file()));
    must(fs::create_dir(place.file()));
    list.used(Path::new(r"C:\c.log"));
    assert!(list.shutdown().is_err());
}

#[test]
fn without_a_place_the_list_is_in_memory_only() {
    let mut list = start(None);
    assert!(!list.is_stored());
    list.used(Path::new(r"C:\a.log"));
    settle(&mut list);
    assert_eq!(shown(&list), [r"C:\a.log"]);
    must(list.shutdown());
}

/// A history with these files; the closed ones are marked with `false`.
fn history(files: &[(&str, bool)]) -> SessionHistory {
    let mut history = SessionHistory::default();
    for (raw, (path, is_open)) in (1..).zip(files) {
        let source = SourceId::from_raw(raw);
        must(history.opened(source, Path::new(path), EncodingChoice::Detect, FIRST));
        if !is_open {
            must(history.closed(source, FIRST));
        }
    }
    history
}

#[test]
fn every_file_of_the_session_is_listed_once() {
    let place = Place::new();
    place.store(&[r"C:\old.log", r"C:\open.log"]);
    let mut list = place.list();
    settle(&mut list);
    let history = history(&[
        (r"C:\closed.log", false),
        (r"C:\OPEN.log", true),
        (r"C:\never-shown.log", true),
    ]);
    let rows = list.rows(&history);
    let states: Vec<_> = rows
        .iter()
        .map(|row| (row.path.display().to_string(), row.is_open))
        .collect();
    let expected = [
        (r"C:\old.log", None),
        (r"C:\open.log", Some(true)),
        (r"C:\never-shown.log", Some(true)),
        (r"C:\closed.log", Some(false)),
    ];
    assert_eq!(
        states,
        expected.map(|(path, is_open)| (path.to_owned(), is_open))
    );
}

#[test]
fn one_file_or_all_are_removed_also_those_of_the_session() {
    let place = Place::new();
    place.store(&[r"C:\a.log", r"C:\b.log", r"C:\c.log"]);
    let mut list = place.list();
    settle(&mut list);
    let history = history(&[(r"C:\b.log", true), (r"C:\d.log", false)]);
    list.remove(Path::new(r"C:\b.log"));
    list.remove(Path::new(r"C:\D.log"));
    settle(&mut list);
    assert_eq!(paths(&list.rows(&history)), [r"C:\a.log", r"C:\c.log"]);
    assert_eq!(place.stored(), [r"C:\a.log", r"C:\c.log"]);
    list.used(Path::new(r"C:\b.log"));
    assert_eq!(list.rows(&history).len(), 3, "it is used again");
    list.clear(&history);
    settle(&mut list);
    assert!(list.rows(&history).is_empty());
    let text = must(fs::read_to_string(place.file()));
    assert!(!text.contains("log"), "no path is left: {text}");
}

#[test]
fn files_are_looked_at_only_when_asked() {
    let place = Place::new();
    let there = place.0.0.join("there.log");
    let gone = place.0.0.join("gone.log");
    must(fs::write(&there, "text"));
    place.store(&[&there.display().to_string(), &gone.display().to_string()]);
    let mut list = place.list();
    settle(&mut list);
    let checks = |list: &RecentList| -> Vec<RecentCheck> {
        let rows = list.rows(&no_history());
        rows.iter().map(|row| row.check).collect()
    };
    assert_eq!(checks(&list), [RecentCheck::NotChecked; 2]);
    let rows = list.rows(&no_history());
    list.check(rows.iter().map(|row| row.path.as_path()));
    assert_eq!(checks(&list), [RecentCheck::Checking; 2]);
    settle(&mut list);
    assert_eq!(
        checks(&list),
        [
            RecentCheck::Available,
            RecentCheck::Unavailable(OpenFailure::NotFound)
        ]
    );
    list.stop_checking();
    assert_eq!(checks(&list), [RecentCheck::NotChecked; 2]);
    assert!(!list.is_checking());
}

#[test]
fn a_change_while_the_list_is_being_stored_is_stored_too() {
    let place = Place::new();
    let mut list = place.list();
    settle(&mut list);
    list.used(Path::new(r"C:\a.log"));
    // The task begins here, and its end is not seen before the next poll.
    list.poll();
    assert!(list.is_busy());
    list.used(Path::new(r"C:\b.log"));
    settle(&mut list);
    assert_eq!(place.stored(), [r"C:\b.log", r"C:\a.log"]);
}

#[test]
fn a_removed_file_that_is_used_again_stays_listed_for_the_session() {
    let mut list = start(None);
    let history = history(&[(r"C:\a.log", true)]);
    list.remove(Path::new(r"C:\a.log"));
    assert!(list.rows(&history).is_empty());
    list.used(Path::new(r"C:\a.log"));
    // More files than the stored list holds.
    for count in 0..20 {
        list.used(Path::new(&format!(r"C:\{count}.log")));
    }
    let rows = list.rows(&history);
    assert_eq!(rows.len(), 21);
    assert_eq!(rows[20].path, Path::new(r"C:\a.log"));
}

#[test]
fn the_files_at_the_top_of_a_long_list_are_looked_at() {
    let mut list = start(None);
    let names: Vec<String> = (0..120).map(|n| format!(r"C:\no\such\{n}.log")).collect();
    let files: Vec<(&str, bool)> = names.iter().map(|name| (name.as_str(), false)).collect();
    let history = history(&files);
    let rows = list.rows(&history);
    list.check(rows.iter().map(|row| row.path.as_path()));
    settle(&mut list);
    let is_known = |row: &RecentRow| row.check == RecentCheck::Unavailable(OpenFailure::NotFound);
    let known: Vec<bool> = list.rows(&history).iter().map(is_known).collect();
    assert_eq!(known, [vec![true; 100], vec![false; 20]].concat());
}
