use std::fs;
use std::os::windows::fs::OpenOptionsExt;

use logsy_app::{SessionConfig, TabLimit};
use logsy_platform::{FileMask, WalkOptions};

use crate::support::{Folder, failure, must, names, open, session, session_with, settle};

#[test]
fn the_files_of_a_folder_take_the_place_of_its_tab() {
    let folder = Folder::new();
    let first = folder.write("first.txt", "");
    let last = folder.write("last.txt", "");
    let logs = folder.0.join("logs");
    must(fs::create_dir_all(logs.join("sub")));
    for name in ["b.log", "a.log", "sub/hidden.log"] {
        must(fs::write(logs.join(name), name));
    }
    let mut session = session();
    open(&mut session, &[&first]);
    must(session.open(&logs));
    must(session.open(&last));
    settle(&mut session);
    assert_eq!(
        names(&session),
        ["first.txt", "a.log", "b.log", "*last.txt"]
    );

    let reports = session.take_folder_reports();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].folder, logs);
    assert_eq!((reports[0].opened, reports[0].already_open), (2, 0));
    assert_eq!(reports[0].no_room, 0);
    assert!(session.take_folder_reports().is_empty());
}

#[test]
fn the_first_file_is_shown_if_the_folder_was() {
    let folder = Folder::new();
    for name in ["b.log", "a.log"] {
        folder.write(name, "");
    }
    let mut session = session();
    open(&mut session, &[&folder.0]);
    assert_eq!(names(&session), ["*a.log", "b.log"]);
}

#[test]
fn a_file_that_is_open_already_keeps_its_tab() {
    let folder = Folder::new();
    let a = folder.write("a.log", "");
    folder.write("b.log", "");
    let mut session = session();
    open(&mut session, &[&a, &folder.0]);
    assert_eq!(names(&session), ["*a.log", "b.log"]);
    let reports = session.take_folder_reports();
    assert_eq!((reports[0].opened, reports[0].already_open), (1, 1));
}

#[test]
fn a_folder_without_files_says_so() {
    let folder = Folder::new();
    must(fs::create_dir(folder.0.join("sub")));
    let mut session = session();
    let tab = open(&mut session, &[&folder.0])[0];
    let reason = failure(&session, tab);
    assert!(reason.contains("no files"), "{reason}");
    assert!(reason.contains(&folder.0.display().to_string()), "{reason}");
}

#[test]
fn files_beyond_the_tab_limit_are_counted_and_not_opened() {
    let folder = Folder::new();
    for number in 0..7 {
        folder.write(&format!("{number}.log"), "");
    }
    let elsewhere = Folder::new();
    let other = elsewhere.write("other.txt", "");
    let mut session = session_with(SessionConfig {
        tabs: must(TabLimit::new(4)),
        ..SessionConfig::default()
    });
    open(&mut session, &[&other]);
    open(&mut session, &[&folder.0]);
    assert_eq!(session.tabs().len(), 4);
    let report = &session.take_folder_reports()[0];
    assert_eq!((report.opened, report.no_room), (3, 4));
}

fn masks(patterns: &[&str]) -> Vec<FileMask> {
    let masks = patterns.iter().map(|pattern| must(FileMask::new(pattern)));
    masks.collect()
}

/// A folder with two logs, a text, an archive and a log in a subfolder.
fn mixed_folder() -> Folder {
    let folder = Folder::new();
    must(fs::create_dir(folder.0.join("sub")));
    for name in ["a.log", "b.LOG", "c.txt", "d.gz", "sub/e.log"] {
        must(fs::write(folder.0.join(name), name));
    }
    folder
}

#[test]
fn masks_and_subfolders_choose_the_files() {
    for (include, exclude, with_subfolders, expected) in [
        (&["*.log"][..], &[][..], false, &["*a.log", "b.LOG"][..]),
        (&["*.log", "*.txt"], &["b*"], false, &["*a.log", "c.txt"]),
        (&[], &["*.gz"], true, &["*a.log", "b.LOG", "c.txt", "e.log"]),
        (&["*.log"], &["sub"], true, &["*a.log", "b.LOG"]),
    ] {
        let folder = mixed_folder();
        let options = WalkOptions::new(masks(include), masks(exclude), with_subfolders, 100);
        let mut session = session();
        must(session.open_folder(&folder.0, must(options)));
        settle(&mut session);
        assert_eq!(names(&session), expected, "{include:?} {exclude:?}");
        let report = &session.take_folder_reports()[0];
        assert_eq!((report.over_limit, report.no_room), (0, 0));
    }
}

#[test]
fn the_chosen_limit_is_told_from_missing_room() {
    let folder = Folder::new();
    for number in 0..7 {
        folder.write(&format!("{number}.log"), "");
    }
    for (limit, tabs, opened, over_limit, no_room) in
        [(2, 4, 2, 5, 0), (6, 4, 4, 0, 3), (4, 4, 4, 3, 0)]
    {
        let mut session = session_with(SessionConfig {
            tabs: must(TabLimit::new(tabs)),
            ..SessionConfig::default()
        });
        let options = must(WalkOptions::new(Vec::new(), Vec::new(), false, limit));
        must(session.open_folder(&folder.0, options));
        settle(&mut session);
        let report = &session.take_folder_reports()[0];
        let counts = (report.opened, report.over_limit, report.no_room);
        assert_eq!(counts, (opened, over_limit, no_room), "{limit} of 7");
    }
}

#[test]
fn a_folder_without_a_chosen_file_and_a_path_that_is_none_say_so() {
    let folder = mixed_folder();
    let options = || must(WalkOptions::new(masks(&["*.evtx"]), Vec::new(), true, 10));
    let mut session = session();
    let tab = must(session.open_folder(&folder.0, options()));
    settle(&mut session);
    let reason = failure(&session, tab);
    assert!(reason.contains("no file that you chose"), "{reason}");
    assert!(session.take_folder_reports().is_empty());

    let tab = must(session.open_folder(&folder.0.join("a.log"), options()));
    settle(&mut session);
    let reason = failure(&session, tab);
    assert!(reason.contains("is not a folder"), "{reason}");

    // The same folder with other options, in the same tab.
    let logs = must(WalkOptions::new(masks(&["a*"]), Vec::new(), false, 10));
    must(session.open_folder(&folder.0, logs));
    settle(&mut session);
    assert!(names(&session).contains(&"*a.log".to_owned()));
}

#[test]
fn what_was_skipped_is_reported_also_if_nothing_was_opened() {
    let folder = Folder::new();
    let target = Folder::new();
    let link = folder.0.join("link");
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([&link, &target.0])
        .output();
    assert!(must(made).status.success(), "no junction");
    let mut session = session();
    must(session.open_folder(&folder.0, WalkOptions::default()));
    settle(&mut session);
    let reports = session.take_folder_reports();
    must(fs::remove_dir(&link));
    assert_eq!(reports.len(), 1);
    assert_eq!((reports[0].opened, reports[0].skipped.len()), (0, 1));
    assert_eq!(reports[0].skipped[0].path, link);
}

#[test]
fn a_file_that_cannot_be_opened_counts_for_the_chosen_limit() {
    let folder = Folder::new();
    for name in ["a.log", "b.log", "c.log"] {
        folder.write(name, "");
    }
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(folder.0.join("a.log"));
    let locked = must(locked);
    let options = must(WalkOptions::new(Vec::new(), Vec::new(), false, 2));
    let mut session = session();
    must(session.open_folder(&folder.0, options));
    settle(&mut session);
    drop(locked);
    assert_eq!(names(&session), ["*b.log"]);
    let report = &session.take_folder_reports()[0];
    assert_eq!((report.over_limit, report.no_room), (1, 0));
    assert_eq!(report.skipped.len(), 1);
}
