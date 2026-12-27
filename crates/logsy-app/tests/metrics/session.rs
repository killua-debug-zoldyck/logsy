//! The Metrics tab among the other tabs: one at most, not saved, and said
//! so when saving.

use logsy_app::TabContent;
use logsy_workspace::Workspace;

use crate::metric_support::{MetricsBench, field, forty_minutes_of, metric_line, timed_profile};
use crate::support::{Bench, must, some};

fn save(bench: &mut Bench, name: &str) -> (String, std::path::PathBuf) {
    let path = bench.folder.join(name);
    bench.bench().save_workspace_as(path.clone());
    bench.wait("the save", |bench| !bench.workspace_busy());
    (some(bench.bench().take_workspace_message()), path)
}

#[test]
fn a_metrics_tab_is_not_saved_and_the_message_says_so() {
    let mut bench = Bench::new();
    bench.log("a.log", &metric_line(1, "took=1ms"), timed_profile());
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    let (message, path) = save(&mut bench, "saved.db");
    assert!(
        message.contains("The Metrics chart is not saved in a workspace."),
        "{message}"
    );
    let saved = must(must(Workspace::open(&path)).investigation());
    assert_eq!(saved.tabs.len(), 1, "{:?}", saved.tabs);
    // With the Events chart too, both are named once.
    bench.count();
    let (message, _) = save(&mut bench, "both.db");
    assert!(
        message.contains("The Events and Metrics charts are not saved in a workspace."),
        "{message}"
    );
}

#[test]
fn there_is_one_metrics_tab_and_the_events_chart_adds_none() {
    let mut bench = Bench::new();
    bench.log("a.log", &metric_line(1, "took=1ms"), timed_profile());
    let metrics = must(bench.bench().open_metrics());
    bench.bench().show_frequency();
    assert_eq!(must(bench.bench().open_metrics()), metrics);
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
    assert_eq!(kinds, ["source", "metrics"]);
    let titles = bench.bench().session().tab_titles();
    assert_eq!(titles[1].1, "Metrics", "{titles:?}");
}

#[test]
fn opening_a_workspace_forgets_it() {
    let mut bench = Bench::new();
    bench.log("a.log", &metric_line(1, "took=1ms"), timed_profile());
    let (_, path) = save(&mut bench, "plain.db");
    bench.chart(forty_minutes_of(vec![field("took", "took")]));
    bench.bench().chart_metrics_now();
    bench.bench().open_workspace(path);
    bench.wait("the preview", |bench| bench.workspace_preview().is_some());
    bench.bench().confirm_workspace(false);
    bench.frames_for_a_while();
    assert!(bench.bench().metrics().is_none());
}
