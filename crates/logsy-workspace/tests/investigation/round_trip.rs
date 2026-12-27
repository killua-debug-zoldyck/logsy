use std::fs;

use logsy_model::SourceId;
use logsy_parser::{ProfileLimits, RegexLimits, Severity, SeverityFilter};
use logsy_workspace::{
    DocumentKind, IfPresent, SavedInvestigation, SavedTab, SavedTimelineView, Workspace,
};
use rusqlite::Connection;

use crate::support::{Folder, full, load, must, plain, saved, time};

#[test]
fn an_investigation_comes_back_identical() {
    let folder = Folder::new();
    let original = full(&folder);
    saved(&folder.workspace(), &original);
    assert_eq!(load(&folder.workspace()), original);
}

#[test]
fn a_timeline_that_shows_no_source_is_not_one_that_shows_all() {
    let folder = Folder::new();
    let view = |sources| {
        SavedTab::Timeline(SavedTimelineView {
            sources,
            ..SavedTimelineView::default()
        })
    };
    let original = SavedInvestigation {
        tabs: vec![view(Some(Vec::new())), view(None)],
        ..SavedInvestigation::default()
    };
    saved(&folder.workspace(), &original);
    assert_eq!(load(&folder.workspace()), original);
}

#[test]
fn a_new_workspace_holds_an_empty_investigation() {
    let folder = Folder::new();
    let path = folder.workspace();
    drop(must(Workspace::create(&path)));
    assert_eq!(load(&path), SavedInvestigation::default());
}

#[test]
fn saving_again_replaces_everything_and_leaves_documents_alone() {
    let folder = Folder::new();
    let path = folder.workspace();
    let mut workspace = must(Workspace::create(&path));
    let kind = DocumentKind::SearchProfile;
    must(workspace.save_document(kind, "mine", "text", IfPresent::Refuse));
    must(workspace.save_investigation(&full(&folder)));

    let smaller = SavedInvestigation {
        sources: vec![plain(r"D:\b.log")],
        tabs: Vec::new(),
        active_tab: None,
        bookmarks: Vec::new(),
    };
    must(workspace.save_investigation(&smaller));
    assert_eq!(must(workspace.investigation()), smaller);
    must(workspace.save_investigation(&SavedInvestigation::default()));
    assert_eq!(
        must(workspace.investigation()),
        SavedInvestigation::default()
    );
    assert_eq!(
        must(workspace.document(kind, "mine")).as_deref(),
        Some("text")
    );
}

#[test]
fn no_log_text_is_stored() {
    let folder = Folder::new();
    let path = folder.workspace();
    let secret = "secret-in-the-log";
    let log = folder.0.join("app.log");
    must(fs::write(&log, format!("{secret}\n{secret}\n")));
    let reader = must(logsy_io::PositionedReader::open(
        &log,
        logsy_io::ReadLimits::default(),
    ));
    let mut investigation = full(&folder);
    investigation.sources[0].evidence = Some(must(logsy_io::SourceEvidence::of(&reader)));
    saved(&path, &investigation);
    let bytes = must(fs::read(&path));
    assert!(!bytes.windows(6).any(|part| part == b"secret"));
}

#[test]
fn equal_profiles_are_stored_once() {
    let folder = Folder::new();
    let path = folder.workspace();
    saved(&path, &full(&folder));
    let raw = must(Connection::open(&path));
    let count = "SELECT count(*) FROM source_profiles";
    let profiles: i64 = must(raw.query_row(count, [], |row| row.get(0)));
    assert_eq!(profiles, 1, "two sources share one text");
}

#[test]
fn an_interrupted_save_leaves_the_old_investigation() {
    let folder = Folder::new();
    let path = folder.workspace();
    let original = full(&folder);
    saved(&path, &original);

    // The same statements, cut off before the commit.
    let mut raw = must(Connection::open(&path));
    let cut = must(raw.transaction());
    must(cut.execute_batch(
        "DELETE FROM timeline_sources; DELETE FROM timeline_views; DELETE FROM source_views;
         DELETE FROM tabs;",
    ));
    drop(cut);
    drop(raw);
    assert_eq!(load(&path), original);
}

#[test]
fn a_timeline_filter_is_rebuilt_for_the_sources_of_the_session() {
    let folder = Folder::new();
    let SavedTab::Timeline(view) = &full(&folder).tabs[1] else {
        panic!("a timeline");
    };
    let ids = [8, 9, 10].map(SourceId::from_raw);
    let filter = must(view.filter(&ids, &RegexLimits::default()));
    let shown: Vec<_> = filter.sources.iter().flatten().map(|id| id.get()).collect();
    assert_eq!(shown, [8, 10]);
    assert_eq!(filter.time, view.time);
    assert_eq!(
        filter.severity,
        Some(SeverityFilter::at_least(Severity::Warning).and_unknown())
    );
    assert!(filter.text.is_some_and(|query| query.is_match("a x b")));

    let nothing = must(SavedTimelineView::default().filter(&ids, &RegexLimits::default()));
    assert!(nothing.sources.is_none() && nothing.time.is_none());
    assert!(nothing.severity.is_none() && nothing.text.is_none());
}

#[test]
fn a_filter_that_this_logsy_refuses_is_an_error_of_its_own_tab() {
    let view = SavedTimelineView {
        text: Some("schema_version = 9\n".to_owned()),
        at: Some(time(1, 0)),
        ..SavedTimelineView::default()
    };
    let error = view
        .filter(&[], &RegexLimits::default())
        .expect_err("newer");
    assert!(error.to_string().contains("newer"), "{error}");
}

#[test]
fn a_sources_profile_and_zone_are_validated_when_they_are_used() {
    let folder = Folder::new();
    let source = &full(&folder).sources[0];
    let profile = must(source.parser_profile(&ProfileLimits::default()));
    assert_eq!(profile.as_ref().map(|one| one.name()), Some("mine"));
    let zone = must(source.source_time_zone());
    assert_eq!(zone.as_ref().map(|one| one.name()), Some("America/Toronto"));

    let mut broken = plain(r"C:\a.log");
    assert!(must(broken.parser_profile(&ProfileLimits::default())).is_none());
    assert!(must(broken.source_time_zone()).is_none());
    broken.profile = Some("schema_version = 1\n".to_owned());
    broken.time_zone = Some("Mars/Base".to_owned());
    assert!(broken.parser_profile(&ProfileLimits::default()).is_err());
    assert!(broken.source_time_zone().is_err());
}
