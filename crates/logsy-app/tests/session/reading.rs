//! The choice of profile, zone and year of a source, and the timeline tab,
//! as they are kept, saved and restored.

use std::collections::BTreeSet;

use logsy_app::{ReadingChoice, ReadingChoiceError, Session, TabContent, TabId, TimelineTab};
use logsy_model::{CancellationToken, SourceId};
use logsy_parser::{BuiltinProfile, Severity, SeverityFilter, TimeRange, UtcTimestamp};
use logsy_workspace::{SavedInvestigation, SavedTab, SavedTimelineView, Workspace};

use crate::support::{Folder, must, names, open, session, settle, some, source_of};

fn saved(session: &Session) -> SavedInvestigation {
    some(
        session
            .snapshot()
            .into_investigation(&CancellationToken::new()),
    )
}

fn chosen() -> ReadingChoice {
    let mut choice = ReadingChoice {
        time_zone: Some("Europe/Berlin".to_owned()),
        reference_year: Some(2025),
        ..ReadingChoice::default()
    };
    choice.set_builtin(Some(BuiltinProfile::GenericText));
    choice
}

fn reading(session: &Session, tab: TabId) -> ReadingChoice {
    some(session.source(source_of(session, tab)))
        .reading()
        .clone()
}

fn timeline(session: &Session, tab: TabId) -> TimelineTab {
    match some(session.tab(tab)).content() {
        TabContent::Timeline(timeline) => timeline.clone(),
        TabContent::Source(_) | TabContent::Metrics(_) => {
            panic!("not the timeline")
        }
    }
}

fn at(seconds: i64) -> UtcTimestamp {
    some(UtcTimestamp::from_unix(seconds, 0))
}

fn ids(ids: &[SourceId]) -> Option<BTreeSet<SourceId>> {
    Some(ids.iter().copied().collect())
}

#[test]
fn a_chosen_reading_is_saved_and_restored() {
    let folder = Folder::new();
    let a = folder.write("a.log", "a\n");
    let b = folder.write("b.log", "b\n");
    let mut first = session();
    let tabs = open(&mut first, &[&a, &b]);
    must(first.set_reading(source_of(&first, tabs[1]), chosen()));
    assert_eq!(reading(&first, tabs[1]), chosen());
    assert_eq!(reading(&first, tabs[0]), ReadingChoice::default());
    let investigation = saved(&first);
    assert_eq!(investigation.sources[1].profile, chosen().profile);
    assert_eq!(investigation.sources[1].time_zone, chosen().time_zone);
    assert_eq!(investigation.sources[1].reference_year, Some(2025));
    assert_eq!(investigation.sources[0].profile, None);

    let mut workspace = must(Workspace::create(&folder.0.join("saved.logsy")));
    must(workspace.save_investigation(&investigation));
    let mut second = session();
    must(second.restore(must(workspace.investigation())));
    let tabs: Vec<_> = second.tabs().iter().map(|tab| tab.id()).collect();
    assert_eq!(reading(&second, tabs[1]), chosen(), "before it is open");
    settle(&mut second);
    assert_eq!(reading(&second, tabs[1]), chosen());
    assert_eq!(saved(&second), investigation);
}

#[test]
fn a_refused_reading_leaves_the_one_before() {
    let folder = Folder::new();
    let a = folder.write("a.log", "a\n");
    let mut session = session();
    let tabs = open(&mut session, &[&a]);
    let source = source_of(&session, tabs[0]);
    must(session.set_reading(source, chosen()));
    let wrong = ReadingChoice {
        reference_year: Some(-5),
        ..ReadingChoice::default()
    };
    let refused = session.set_reading(source, wrong);
    assert_eq!(refused, Err(ReadingChoiceError::Year { year: -5 }));
    assert_eq!(reading(&session, tabs[0]), chosen());
}

#[test]
fn a_closed_and_reopened_tab_keeps_its_reading() {
    let folder = Folder::new();
    let a = folder.write("a.log", "a\n");
    let mut session = session();
    let tabs = open(&mut session, &[&a]);
    must(session.set_reading(source_of(&session, tabs[0]), chosen()));
    session.close(tabs[0]);
    settle(&mut session);
    let tab = some(must(session.reopen_closed()));
    settle(&mut session);
    assert_eq!(reading(&session, tab), chosen());
}

#[test]
fn there_is_one_timeline_tab() {
    let folder = Folder::new();
    let a = folder.write("a.log", "a\n");
    let mut session = session();
    let tabs = open(&mut session, &[&a]);
    let first = must(session.open_timeline());
    assert_eq!(names(&session), ["a.log", "*timeline"]);
    session.activate(tabs[0]);
    assert_eq!(must(session.open_timeline()), first);
    assert_eq!(names(&session), ["a.log", "*timeline"]);
    assert_eq!(timeline(&session, first), TimelineTab::default());
}

#[test]
fn a_timeline_filter_is_saved_and_restored() {
    let folder = Folder::new();
    let a = folder.write("a.log", "a\n");
    let b = folder.write("b.log", "b\n");
    let mut first = session();
    open(&mut first, &[&a, &b]);
    let mut investigation = saved(&first);
    let view = SavedTimelineView {
        sources: Some(vec![1]),
        time: Some(must(TimeRange::new(at(10), at(20)))),
        severity: Some(SeverityFilter::at_least(Severity::Warning)),
        text: Some("kept as it is".to_owned()),
        at: Some(at(12)),
    };
    investigation.tabs.push(SavedTab::Timeline(view.clone()));
    let mut second = session();
    must(second.restore(investigation.clone()));
    let tabs: Vec<_> = second.tabs().iter().map(|tab| tab.id()).collect();
    let expected = TimelineTab {
        sources: ids(&[source_of(&second, tabs[1])]),
        time: view.time,
        severity: view.severity,
        text: view.text,
        at: view.at,
    };
    assert_eq!(timeline(&second, tabs[2]), expected);
    settle(&mut second);
    assert_eq!(saved(&second), investigation);
}

#[test]
fn saved_places_follow_their_sources_after_one_is_closed() {
    let folder = Folder::new();
    let paths = ["a.log", "b.log", "c.log"].map(|name| folder.write(name, "x\n"));
    let mut first = session();
    open(&mut first, &[&paths[0], &paths[1], &paths[2]]);
    let mut investigation = saved(&first);
    investigation
        .tabs
        .push(SavedTab::Timeline(SavedTimelineView {
            sources: Some(vec![1, 2]),
            ..SavedTimelineView::default()
        }));
    let mut session = session();
    must(session.restore(investigation));
    settle(&mut session);
    let tabs: Vec<_> = session.tabs().iter().map(|tab| tab.id()).collect();
    let shown = |session: &Session| match saved(session).tabs.last() {
        Some(SavedTab::Timeline(view)) => view.sources.clone(),
        other => panic!("{other:?}"),
    };
    session.close(tabs[0]);
    settle(&mut session);
    assert_eq!(shown(&session), Some(vec![0, 1]), "b and c moved down");
    session.close(tabs[1]);
    settle(&mut session);
    assert_eq!(shown(&session), Some(vec![0]), "only c is left");
}
