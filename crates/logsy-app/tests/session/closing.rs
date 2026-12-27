use std::fs;
use std::sync::Arc;

use logsy_app::SourceState;

use crate::support::{Folder, must, names, open, session, settle, some, source_of};

#[test]
fn closing_the_active_tab_shows_its_right_neighbour_or_the_last() {
    let folder = Folder::new();
    let paths = ["a", "b", "c", "d"].map(|name| folder.write(name, ""));
    let mut session = session();
    let tabs = open(&mut session, &paths.iter().collect::<Vec<_>>());
    session.activate(tabs[1]);
    session.close(tabs[1]);
    assert_eq!(names(&session), ["a", "*c", "d"]);
    session.close(tabs[3]);
    session.close(tabs[2]);
    assert_eq!(names(&session), ["*a"]);
    session.close(tabs[0]);
    assert!(names(&session).is_empty());
    assert_eq!(session.active(), None);
}

#[test]
fn closing_another_tab_leaves_the_active_one() {
    let folder = Folder::new();
    let paths = ["a", "b"].map(|name| folder.write(name, ""));
    let mut session = session();
    let tabs = open(&mut session, &paths.iter().collect::<Vec<_>>());
    session.close(tabs[0]);
    assert_eq!(names(&session), ["*b"]);
}

#[test]
fn the_last_tab_of_a_source_closes_it_and_remembers_its_file() {
    let folder = Folder::new();
    let path = folder.write("a.log", "text\n");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    let source = source_of(&session, tab);
    let second = some(must(session.another_tab(tab)));

    session.close(tab);
    assert!(session.source(source).is_some(), "a tab still shows it");
    session.close(second);
    assert!(session.source(source).is_none());
    settle(&mut session);
    let entry = some(session.history().entry(source));
    assert!(matches!(
        &entry.state,
        SourceState::Closed { evidence: Some(evidence) } if evidence.tail.span.len() == 5
    ));
}

/// Windows refuses to rename a folder that holds an open file.
fn is_released(folder: &Folder) -> bool {
    let moved = folder.0.join("moved");
    let released = fs::rename(folder.0.join("logs"), &moved).is_ok();
    if released {
        must(fs::rename(&moved, folder.0.join("logs")));
    }
    released
}

#[test]
fn a_closed_file_is_released_once_no_task_reads_it() {
    let folder = Folder::new();
    must(fs::create_dir(folder.0.join("logs")));
    let path = folder.write("logs/a.log", "text\n");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    let source = some(session.source(source_of(&session, tab)));
    // A task that reads the source holds its file like this.
    let reader = Arc::clone(&some(source.file()).reader);
    assert!(!is_released(&folder));

    session.close(tab);
    settle(&mut session);
    assert!(!is_released(&folder), "the task still reads it");
    assert_eq!(must(reader.current_len()), 5);
    drop(reader);
    assert!(is_released(&folder));
}

#[test]
fn closing_a_file_that_is_still_opening_leaves_nothing_behind() {
    let folder = Folder::new();
    must(fs::create_dir(folder.0.join("logs")));
    let path = folder.write("logs/a.log", "");
    let mut session = session();
    let tab = must(session.open(&path));
    session.close(tab);
    assert!(session.sources().is_empty());
    let other = folder.write("b.log", "");
    open(&mut session, &[&other]);
    assert_eq!(names(&session), ["*b.log"]);
    assert_eq!(session.history().iter().count(), 1, "only the other one");
    session.shutdown();
    assert!(is_released(&folder));
}

#[test]
fn shutting_down_right_after_closing_releases_everything() {
    let folder = Folder::new();
    must(fs::create_dir(folder.0.join("logs")));
    let paths = ["logs/a", "logs/b", "logs/c"].map(|name| folder.write(name, ""));
    let mut session = session();
    let tabs = open(&mut session, &paths.iter().collect::<Vec<_>>());
    session.close(tabs[0]);
    session.close(tabs[1]);
    must(session.open(&paths[0]));
    session.shutdown();
    assert!(is_released(&folder));
}
