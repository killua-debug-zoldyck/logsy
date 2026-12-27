//! The Events chart beside the tabs: no tab of its own, off until asked,
//! hidden and shown again, not saved, and forgotten with a workspace.

use logsy_app::{FrequencyStage, TabContent};
use logsy_workspace::{SavedTab, Workspace};

use crate::support::{Bench, must, some, text_in_utc, text_line};

fn saved_with_a_chart() -> (Bench, std::path::PathBuf) {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(1, "INFO", "x"), text_in_utc());
    bench.count();
    must(bench.bench().open_timeline());
    let path = bench.folder.join("saved.db");
    bench.bench().save_workspace_as(path.clone());
    bench.wait("the save", |bench| !bench.workspace_busy());
    (bench, path)
}

#[test]
fn a_shown_chart_is_not_saved_and_the_message_says_so() {
    let (mut bench, path) = saved_with_a_chart();
    let message = some(bench.bench().take_workspace_message());
    assert!(message.contains("Workspace saved"), "{message}");
    assert!(
        message.contains("The Events chart is not saved in a workspace."),
        "{message}"
    );
    let saved = must(must(Workspace::open(&path)).investigation());
    assert_eq!(saved.tabs.len(), 2, "{:?}", saved.tabs);
    // Hidden, nothing is said about it.
    bench.bench().hide_frequency();
    let again = bench.folder.join("again.db");
    bench.bench().save_workspace_as(again);
    bench.wait("the save", |bench| !bench.workspace_busy());
    let message = some(bench.bench().take_workspace_message());
    assert!(!message.contains("Events"), "{message}");
}

#[test]
fn the_active_saved_tab_is_the_timeline() {
    let (_bench, path) = saved_with_a_chart();
    let saved = must(must(Workspace::open(&path)).investigation());
    assert_eq!(saved.active_tab, Some(1));
    assert!(matches!(saved.tabs[1], SavedTab::Timeline(_)));
}

#[test]
fn the_events_chart_has_no_tab_of_its_own() {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(1, "INFO", "x"), text_in_utc());
    let source = bench.bench().session().active();
    bench.bench().show_frequency();
    assert_eq!(bench.bench().session().active(), source);
    let timeline = must(bench.bench().open_timeline());
    bench.bench().show_frequency();
    let kinds: Vec<_> = bench
        .bench()
        .session()
        .tabs()
        .iter()
        .map(|tab| match tab.content() {
            TabContent::Source(_) => "source",
            TabContent::Timeline(_) => "timeline",
            TabContent::Metrics(_) => "metrics",
        })
        .collect();
    assert_eq!(kinds, ["source", "timeline"]);
    assert_eq!(bench.bench().session().active(), Some(timeline));
    let titles = bench.bench().session().tab_titles();
    assert!(
        titles.iter().all(|(_, title)| title != "Events"),
        "{titles:?}"
    );
}

#[test]
fn it_is_off_until_asked_and_counts_only_while_shown() {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(1, "INFO", "x"), text_in_utc());
    bench.frames_for_a_while();
    assert!(!bench.bench().is_frequency_shown());
    assert!(bench.bench().frequency().is_none());
    // Hidden before it was counted, it is not counted.
    bench.bench().show_frequency();
    bench.bench().hide_frequency();
    bench.frames_for_a_while();
    assert_eq!(bench.active().stage(), &FrequencyStage::Waiting);
    bench.bench().show_frequency();
    bench.wait_for_end();
    assert_eq!(bench.counted().values(0..1).map(|one| one.total), Some(1));
}

#[test]
fn a_hidden_chart_keeps_its_counts_and_counts_nothing_when_shown_again() {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(1, "INFO", "x"), text_in_utc());
    bench.count();
    bench.bench().hide_frequency();
    assert!(!bench.bench().is_frequency_shown());
    bench.frames_for_a_while();
    bench.bench().show_frequency();
    bench.frame();
    assert!(bench.bench().is_frequency_shown());
    assert_eq!(bench.active().stage(), &FrequencyStage::Counted);
}

#[test]
fn opening_a_workspace_forgets_it() {
    let (mut bench, path) = saved_with_a_chart();
    assert!(bench.bench().frequency().is_some());
    bench.bench().count_now();
    bench.bench().open_workspace(path);
    bench.wait("the preview", |bench| bench.workspace_preview().is_some());
    bench.bench().confirm_workspace(false);
    bench.frames_for_a_while();
    assert!(bench.bench().frequency().is_none());
    assert!(!bench.bench().is_frequency_shown());
}
