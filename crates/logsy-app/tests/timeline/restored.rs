//! The timeline tab of a restored investigation.

use logsy_app::TimelineStage;
use logsy_parser::{Severity, SeverityFilter};
use logsy_workspace::{SavedInvestigation, SavedSource, SavedTab, SavedTimelineView};

use crate::support::{Bench, must, row, text_in_utc, text_line};

fn saved(bench: &Bench, active_tab: usize) -> SavedInvestigation {
    let source = |name: &str, text: &str| SavedSource {
        path: bench.write(name, text),
        label: name.to_owned(),
        encoding: Default::default(),
        profile: text_in_utc().profile,
        time_zone: Some("UTC".to_owned()),
        reference_year: None,
        generation: logsy_model::FileGeneration::FIRST,
        evidence: None,
    };
    let a = [(0, "INFO"), (2, "ERROR")].map(|(at, level)| text_line(at, level, "a"));
    let filtered = SavedTimelineView {
        sources: Some(vec![0]),
        severity: Some(SeverityFilter::at_least(Severity::Error)),
        ..SavedTimelineView::default()
    };
    SavedInvestigation {
        sources: vec![
            source("a.log", &a.concat()),
            source("b.log", &text_line(1, "ERROR", "b")),
        ],
        tabs: vec![
            SavedTab::Source {
                source: 0,
                view: Default::default(),
            },
            SavedTab::Timeline(filtered),
        ],
        active_tab: Some(active_tab),
        bookmarks: Vec::new(),
    }
}

#[test]
fn a_restored_timeline_builds_with_its_filters() {
    let mut bench = Bench::new();
    let investigation = saved(&bench, 1);
    must(bench.bench().session_mut().restore(investigation));
    bench.wait_for_end();
    assert_eq!(bench.rows(), [row("a.log", 2)]);
    let hidden = bench.timeline().counts().hidden;
    assert_eq!((hidden.source, hidden.severity), (1, 1));
}

#[test]
fn it_is_built_only_once_its_tab_is_shown() {
    let mut bench = Bench::new();
    let investigation = saved(&bench, 0);
    must(bench.bench().session_mut().restore(investigation));
    bench.settle();
    bench.frames_for_a_while();
    assert!(bench.bench().timeline().is_none());
    let timeline = bench.bench().session().tabs()[1].id();
    bench.bench().session_mut().activate(timeline);
    bench.frame();
    assert_ne!(
        some_stage(&mut bench),
        TimelineStage::Waiting,
        "it starts in the first frame that shows it"
    );
    bench.wait_for_end();
    assert_eq!(bench.rows(), [row("a.log", 2)]);
}

fn some_stage(bench: &mut Bench) -> TimelineStage {
    bench.active().stage().clone()
}

#[test]
fn a_waiting_timeline_that_is_hidden_does_not_start() {
    let mut bench = Bench::new();
    let line = text_line(0, "INFO", "a");
    let source = bench.log("a.log", &line, Default::default());
    let log = bench.bench().session().tabs()[0].id();
    must(bench.bench().open_timeline());
    bench.bench().session_mut().activate(log);
    must(bench.bench().set_reading(source, text_in_utc()));
    bench.frames_for_a_while();
    assert_eq!(some_stage(&mut bench), TimelineStage::Waiting);
    must(bench.bench().open_timeline());
    bench.wait_for_end();
    assert_eq!(bench.rows(), [row("a.log", 1)]);
}

#[test]
fn replacing_the_workspace_drops_the_timeline_at_once() {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(0, "INFO", "a"), text_in_utc());
    bench.build();
    let path = bench.folder.join("saved.logsy");
    bench.bench().save_workspace_as(path.clone());
    bench.wait("the save", |bench| !bench.workspace_busy());
    bench.bench().open_workspace(path);
    bench.wait("the preview", |bench| bench.workspace_preview().is_some());
    assert!(bench.bench().timeline().is_some());
    bench.bench().confirm_workspace(false);
    assert!(bench.bench().timeline().is_none());
    bench.wait_for_end();
    assert_eq!(bench.rows(), [row("a.log", 1)]);
}
