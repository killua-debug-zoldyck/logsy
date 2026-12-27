use std::fs;

use logsy_app::{Selection, Session, SessionConfig, SessionError, TabLimit, TabPlace};
use logsy_io::EncodingChoice;
use logsy_model::{ByteOffset, CancellationToken};
use logsy_workspace::{
    SavedInvestigation, SavedSource, SavedSourceView, SavedTab, SavedTimelineView, Workspace,
};

use crate::support::{
    Folder, failure, generation, line, must, names, open, pause, paused_at, session, session_with,
    settle, some, source_of,
};

fn saved(session: &Session) -> SavedInvestigation {
    some(
        session
            .snapshot()
            .into_investigation(&CancellationToken::new()),
    )
}

/// Three sources, one of them missing, four tabs and a timeline, a pause, a
/// selection and a bookmark with a note.
fn full_investigation(folder: &Folder) -> SavedInvestigation {
    let a = folder.write("a.log", "one\ntwo\nthree\n");
    let missing = folder.0.join("missing.log");
    let b = folder.write("b.log", "\u{feff}b\n");
    let mut session = session();
    let tabs = open(&mut session, &[&a, &missing, &b]);
    let second = some(must(session.another_tab(tabs[0])));
    pause(&mut session, second, 2, 4);
    let at = line(&session, tabs[0], 3, 8);
    match some(session.source_tab_mut(tabs[0])).place_mut() {
        TabPlace::Ready { selection, .. } => {
            let (from, to) = (ByteOffset::new(9), ByteOffset::new(2));
            *selection = Some(Selection::new(at.source, at.generation, from, to));
        }
        TabPlace::Pending(_) => panic!("the source is not open"),
    }
    must(session.bookmarks_mut().toggle(at));
    must(session.bookmarks_mut().annotate(at, "look here"));
    let mut investigation = saved(&session);
    investigation.sources[0].time_zone = Some("Europe/Berlin".to_owned());
    investigation.sources[0].reference_year = Some(2026);
    investigation.sources[0].label = "a name of its own".to_owned();
    investigation.tabs.insert(
        1,
        SavedTab::Timeline(SavedTimelineView {
            text: Some("not looked at here".to_owned()),
            ..SavedTimelineView::default()
        }),
    );
    investigation.active_tab = Some(2);
    investigation
}

#[test]
fn everything_that_is_open_comes_back_and_is_saved_the_same() {
    let folder = Folder::new();
    let investigation = full_investigation(&folder);
    let mut session = session();
    must(session.restore(investigation.clone()));
    settle(&mut session);
    assert_eq!(
        names(&session),
        [
            "a name of its own",
            "timeline",
            "*a name of its own",
            "missing.log",
            "b.log"
        ]
    );
    let tabs: Vec<_> = session.tabs().iter().map(|tab| tab.id()).collect();
    assert_eq!(paused_at(&session, tabs[2]), Some((2, false)));
    assert!(failure(&session, tabs[3]).contains("missing.log"));
    assert_eq!(saved(&session), investigation);
}

#[test]
fn saving_before_anything_is_open_again_loses_nothing() {
    let folder = Folder::new();
    let investigation = full_investigation(&folder);
    let mut session = session();
    must(session.restore(investigation.clone()));
    // Not polled, so every source is still opening.
    assert_eq!(saved(&session), investigation);
}

#[test]
fn a_changed_file_is_restored_with_stale_places() {
    let folder = Folder::new();
    let investigation = full_investigation(&folder);
    must(fs::remove_file(folder.0.join("a.log")));
    folder.write("a.log", "another log\n");
    let mut session = session();
    must(session.restore(investigation));
    settle(&mut session);
    let tab = session.tabs()[2].id();
    let source = some(session.source(source_of(&session, tab)));
    assert_eq!(some(source.file()).generation, generation(1));
    assert_eq!(paused_at(&session, tab), Some((2, true)));
    let bookmarks: Vec<_> = session
        .bookmarks()
        .iter()
        .map(|one| (one.stale, one.annotation))
        .collect();
    assert_eq!(bookmarks, [(true, Some("look here"))]);
}

#[test]
fn a_saved_session_passes_through_a_workspace_file() {
    let folder = Folder::new();
    let expected = full_investigation(&folder);
    let mut session = session();
    must(session.restore(expected.clone()));
    settle(&mut session);
    let mut workspace = must(Workspace::create(&folder.0.join("saved.logsy")));
    must(workspace.save_investigation(&saved(&session)));
    assert_eq!(must(workspace.investigation()), expected);
}

#[test]
fn only_an_empty_session_can_be_restored_into() {
    let folder = Folder::new();
    let path = folder.write("a", "");
    let mut session = session();
    open(&mut session, &[&path]);
    let refused = session.restore(SavedInvestigation::default());
    assert!(matches!(refused, Err(SessionError::NotEmpty)));
}

fn source_at(folder: &Folder, name: &str) -> SavedSource {
    SavedSource {
        path: folder.0.join(name),
        label: name.to_owned(),
        encoding: EncodingChoice::Detect,
        profile: None,
        time_zone: None,
        reference_year: None,
        generation: generation(4),
        evidence: None,
    }
}

#[test]
fn a_source_without_a_tab_gets_one_and_too_many_are_refused() {
    let folder = Folder::new();
    let investigation = SavedInvestigation {
        sources: vec![source_at(&folder, "a"), source_at(&folder, "b")],
        tabs: vec![SavedTab::Source {
            source: 1,
            view: SavedSourceView::default(),
        }],
        ..SavedInvestigation::default()
    };
    let mut small = session_with(SessionConfig {
        tabs: must(TabLimit::new(1)),
        ..SessionConfig::default()
    });
    let refused = small.restore(investigation.clone());
    assert!(matches!(refused, Err(SessionError::TooManyTabs { max: 1 })));
    assert!(small.tabs().is_empty() && small.sources().is_empty());

    let mut session = session();
    must(session.restore(investigation.clone()));
    assert_eq!(names(&session), ["*b", "a"]);
    assert_eq!(
        saved(&session).sources,
        investigation.sources,
        "their generations included"
    );
}

#[test]
fn a_cancelled_save_gives_nothing() {
    let folder = Folder::new();
    let path = folder.write("a", "");
    let mut session = session();
    open(&mut session, &[&path]);
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(session.snapshot().into_investigation(&cancel).is_none());
}
