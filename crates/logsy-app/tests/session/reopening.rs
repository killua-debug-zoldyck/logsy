use std::fs;

use crate::support::{
    Folder, generation, line, must, names, open, pause, paused_at, session, settle, some, source_of,
};

#[test]
fn a_closed_tab_comes_back_where_it_was() {
    let folder = Folder::new();
    let paths = ["a", "b", "c"].map(|name| folder.write(name, "one\ntwo\n"));
    let mut session = session();
    let tabs = open(&mut session, &paths.iter().collect::<Vec<_>>());
    let source = source_of(&session, tabs[1]);
    pause(&mut session, tabs[1], 2, 4);
    session.close(tabs[1]);
    settle(&mut session);
    assert_eq!(names(&session), ["a", "*c"]);

    let back = some(must(session.reopen_closed()));
    settle(&mut session);
    assert_eq!(names(&session), ["a", "*b", "c"]);
    assert_eq!(source_of(&session, back), source, "the same source");
    let file = some(some(session.source(source)).file());
    assert_eq!((file.generation, file.changed), (generation(0), None));
    assert_eq!(paused_at(&session, back), Some((2, false)));
    assert!(must(session.reopen_closed()).is_none());
}

#[test]
fn tabs_come_back_last_closed_first() {
    let folder = Folder::new();
    let paths = ["a", "b"].map(|name| folder.write(name, ""));
    let mut session = session();
    let tabs = open(&mut session, &paths.iter().collect::<Vec<_>>());
    session.close(tabs[0]);
    session.close(tabs[1]);
    must(session.reopen_closed());
    assert_eq!(names(&session), ["*b"]);
    must(session.reopen_closed());
    assert_eq!(names(&session), ["*a", "b"]);
    settle(&mut session);
}

#[test]
fn a_file_that_was_replaced_is_another_generation_and_its_places_are_stale() {
    let folder = Folder::new();
    let path = folder.write("a", "one\ntwo\n");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    let source = source_of(&session, tab);
    let at = line(&session, tab, 2, 4);
    must(session.bookmarks_mut().toggle(at));
    pause(&mut session, tab, 2, 4);
    session.close(tab);
    settle(&mut session);
    must(fs::remove_file(&path));
    folder.write("a", "something else entirely\n");

    let back = some(must(session.reopen_closed()));
    settle(&mut session);
    let file = some(some(session.source(source)).file());
    assert_eq!(file.generation, generation(1));
    assert!(file.changed.is_some());
    assert_eq!(paused_at(&session, back), Some((2, true)));
    let stale: Vec<_> = session.bookmarks().iter().map(|one| one.stale).collect();
    assert_eq!(stale, [true]);
}

#[test]
fn bookmarks_survive_closing_and_opening_again() {
    let folder = Folder::new();
    let path = folder.write("a", "one\ntwo\n");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    let at = line(&session, tab, 2, 4);
    must(session.bookmarks_mut().toggle(at));
    session.close(tab);
    settle(&mut session);
    open(&mut session, &[&path]);
    let stale: Vec<_> = session.bookmarks().iter().map(|one| one.stale).collect();
    assert_eq!(stale, [false]);
}

#[test]
fn reopening_at_once_waits_for_what_is_remembered_of_the_file() {
    let folder = Folder::new();
    let path = folder.write("a", "one\n");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    let source = source_of(&session, tab);
    session.close(tab);
    // No poll in between: the evidence is not taken yet.
    must(session.reopen_closed());
    settle(&mut session);
    let file = some(some(session.source(source)).file());
    assert_eq!((file.generation, file.changed), (generation(0), None));
}

#[test]
fn opening_a_closed_path_again_is_the_same_source() {
    let folder = Folder::new();
    let path = folder.write("a", "one\n");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    let source = source_of(&session, tab);
    session.close(tab);
    settle(&mut session);
    let again = open(&mut session, &[&path])[0];
    assert_eq!(source_of(&session, again), source);
    // The closed tab shows the same source, so it needs no second one.
    let back = some(must(session.reopen_closed()));
    assert_eq!(source_of(&session, back), source);
    assert_eq!(session.sources().len(), 1);
    assert_eq!(paused_at(&session, back), None, "it is ready at once");
}

#[test]
fn a_tab_closed_while_it_was_opening_comes_back_too() {
    let folder = Folder::new();
    let path = folder.write("a", "one\n");
    let mut session = session();
    let tab = must(session.open(&path));
    session.close(tab);
    let back = some(must(session.reopen_closed()));
    settle(&mut session);
    let file = some(some(session.source(source_of(&session, back))).file());
    assert_eq!((file.generation, file.changed), (generation(0), None));
    assert_eq!(session.sources().len(), 1);
}

#[test]
fn a_file_that_is_gone_fails_and_can_be_tried_again_as_the_same_source() {
    let folder = Folder::new();
    let path = folder.write("a", "one\n");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    let source = source_of(&session, tab);
    session.close(tab);
    settle(&mut session);
    let hidden = folder.0.join("hidden");
    must(fs::rename(&path, &hidden));
    let back = some(must(session.reopen_closed()));
    settle(&mut session);
    assert!(some(session.source(source)).file().is_none());

    must(fs::rename(&hidden, &path));
    session.retry(back);
    settle(&mut session);
    let file = some(some(session.source(source)).file());
    assert_eq!((file.generation, file.changed), (generation(0), None));
}
