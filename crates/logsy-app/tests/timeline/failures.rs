//! The cap, and sources that fail.

use std::fs;

use logsy_app::{LeftOutReason, TimelineStage, WorkbenchConfig};
use logsy_parser::{TimelineCap, TimelineConfig};
use logsy_workspace::{SavedInvestigation, SavedSource, SavedTab};

use crate::support::{Bench, must, row, some, text_in_utc, text_line};

#[test]
fn the_cap_keeps_the_earliest_and_gives_the_notice() {
    let config = WorkbenchConfig {
        timeline: TimelineConfig {
            cap: must(TimelineCap::new(3)),
            ..TimelineConfig::default()
        },
        ..WorkbenchConfig::default()
    };
    let mut bench = Bench::with(config);
    let text: String = (0..5).map(|at| text_line(at, "INFO", "x")).collect();
    bench.log("app.log", &text, text_in_utc());
    bench.build();
    let rows: Vec<_> = (1..=3).map(|line| row("app.log", line)).collect();
    assert_eq!(bench.rows(), rows);
    let notice = bench.timeline().notice().map(|notice| notice.to_string());
    assert!(notice.is_some_and(|notice| notice.contains("first 3 of 5")));
}

#[test]
fn a_source_missing_at_restore_is_listed_and_the_others_stay() {
    let mut bench = Bench::new();
    let here = bench.write("here.log", &text_line(0, "INFO", "a"));
    let gone = bench.folder.join("gone.log");
    let source = |path: std::path::PathBuf, label: &str| SavedSource {
        path,
        label: label.to_owned(),
        encoding: Default::default(),
        profile: text_in_utc().profile,
        time_zone: Some("UTC".to_owned()),
        reference_year: None,
        generation: logsy_model::FileGeneration::FIRST,
        evidence: None,
    };
    let saved = SavedInvestigation {
        sources: vec![source(gone, "gone.log"), source(here, "here.log")],
        tabs: vec![SavedTab::Timeline(Default::default())],
        active_tab: Some(0),
        bookmarks: Vec::new(),
    };
    must(bench.bench().session_mut().restore(saved));
    bench.wait_for_end();
    assert_eq!(bench.rows(), [row("here.log", 1)]);
    let left = &bench.active().left_out()[0];
    assert_eq!(left.label, "gone.log");
    assert!(
        matches!(&left.reason, LeftOutReason::NotOpen(why) if why.contains("gone.log")),
        "{}",
        left.reason
    );
}

#[test]
fn a_source_that_cannot_be_read_is_reported_and_the_others_stay() {
    let mut bench = Bench::new();
    let locked = bench.log("locked.log", &text_line(0, "INFO", "a"), text_in_utc());
    bench.log("good.log", &text_line(1, "INFO", "b"), text_in_utc());
    // Windows refuses to read a part that another handle holds locked.
    let holder = must(fs::File::open(bench.folder.join("locked.log")));
    must(holder.lock());
    bench.build();
    assert_eq!(bench.active().stage(), &TimelineStage::Built);
    assert_eq!(bench.rows(), [row("good.log", 1)]);
    let failed: Vec<_> = bench.timeline().reports().iter().collect();
    let failed = some(failed.iter().find(|report| report.result.is_err()));
    assert_eq!(failed.source, locked);
    must(holder.unlock());
}
