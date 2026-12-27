use std::path::Path;

use logsy_app::{SessionError, SourceStage, SourceState};
use logsy_io::SourceEncoding;

use crate::support::{
    Folder, failure, generation, must, names, open, session, settle, some, source_of,
};

#[test]
fn a_file_opens_in_a_tab_of_its_own() {
    let folder = Folder::new();
    let path = folder.write("app.log", "\u{feff}one\n");
    let mut session = session();
    let tab = must(session.open(&path));
    assert_eq!(session.active(), Some(tab));
    let source = source_of(&session, tab);
    let stage = some(session.source(source)).stage();
    assert!(matches!(stage, SourceStage::Opening));

    settle(&mut session);
    let source = some(session.source(source));
    assert_eq!(source.path(), path);
    let file = some(source.file());
    assert_eq!(file.generation, generation(0));
    assert_eq!(file.encoding.encoding, SourceEncoding::Utf8);
    assert!(file.encoding.has_bom);
    assert_eq!(must(file.reader.current_len()), 7);
    assert_eq!(file.changed, None);
    let entry = some(session.history().entry(source.id()));
    assert_eq!(entry.state, SourceState::Open);
}

#[test]
fn files_open_side_by_side_in_the_order_they_were_given() {
    let folder = Folder::new();
    let paths = ["c.log", "a.log", "b.log"].map(|name| folder.write(name, name));
    let mut session = session();
    open(&mut session, &paths.iter().collect::<Vec<_>>());
    assert_eq!(names(&session), ["c.log", "a.log", "*b.log"]);
    assert!(session.sources().iter().all(|one| one.file().is_some()));
}

#[test]
fn a_path_that_is_open_shows_its_tab_again() {
    let folder = Folder::new();
    let a = folder.write("a.log", "");
    let b = folder.write("b.log", "");
    let mut session = session();
    let tabs = open(&mut session, &[&a, &b]);
    let shouted = a.to_string_lossy().to_uppercase();
    for path in [a.as_path(), Path::new(&shouted)] {
        session.activate(tabs[1]);
        assert_eq!(must(session.open(path)), tabs[0], "{}", path.display());
        assert_eq!(session.active(), Some(tabs[0]));
        assert_eq!(session.tabs().len(), 2);
    }
}

#[test]
fn a_path_that_is_still_opening_is_not_opened_twice() {
    let folder = Folder::new();
    let path = folder.write("a.log", "");
    let mut session = session();
    let first = must(session.open(&path));
    assert_eq!(must(session.open(&path)), first);
    settle(&mut session);
    assert_eq!(session.sources().len(), 1);
}

#[test]
fn a_missing_file_says_why_and_can_be_tried_again() {
    let folder = Folder::new();
    let path = folder.0.join("later.log");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    let reason = failure(&session, tab);
    assert!(reason.contains("later.log"), "{reason}");
    assert_eq!(session.history().iter().count(), 0, "it was never open");

    session.retry(tab);
    settle(&mut session);
    assert!(!failure(&session, tab).is_empty(), "it is still missing");

    folder.write("later.log", "here now\n");
    session.retry(tab);
    settle(&mut session);
    assert!(
        some(session.source(source_of(&session, tab)))
            .file()
            .is_some()
    );
}

#[test]
fn opening_a_path_that_failed_tries_it_again() {
    let folder = Folder::new();
    let path = folder.0.join("later.log");
    let mut session = session();
    let tab = open(&mut session, &[&path])[0];
    folder.write("later.log", "");
    assert_eq!(open(&mut session, &[&path]), [tab]);
    assert!(
        some(session.source(source_of(&session, tab)))
            .file()
            .is_some()
    );
}

#[test]
fn one_failure_does_not_stop_the_others() {
    let folder = Folder::new();
    let good = folder.write("good.log", "");
    let missing = folder.0.join("missing.log");
    let also_good = folder.write("also-good.log", "");
    let mut session = session();
    let tabs = open(&mut session, &[&good, &missing, &also_good]);
    for (tab, opened) in tabs.into_iter().zip([true, false, true]) {
        let source = some(session.source(source_of(&session, tab)));
        assert_eq!(source.file().is_some(), opened, "{}", source.label());
    }
}

#[test]
fn a_relative_path_starts_at_the_current_folder() {
    let mut session = session();
    let tab = must(session.open(Path::new("no-such-file.log")));
    let expected = must(std::env::current_dir()).join("no-such-file.log");
    let source = some(session.source(source_of(&session, tab)));
    assert_eq!(source.path(), expected);
}

#[test]
fn an_empty_path_is_refused() {
    let mut session = session();
    let refused = session.open(Path::new(""));
    assert!(matches!(refused, Err(SessionError::InvalidPath { .. })));
    assert!(session.tabs().is_empty());
}
