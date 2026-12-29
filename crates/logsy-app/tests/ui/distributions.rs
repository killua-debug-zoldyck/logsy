//! The histogram of a series on screen: chosen under the chart, its
//! bins as text with exact totals, keys, the series it shows, and room.

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, vec2};
use logsy_app::{MetricsShape, MetricsTab};
use logsy_parser::{TimeRange, UtcTimestamp};

use crate::accessible::{Tree, name, reached_by_tab};
use crate::log_window::{Window, key, key_with, press};
use crate::metrics::{field, focus_plot, metrics_window, read};
use crate::support::{all_text, must, texts};
use crate::timeline_room::seen;
use crate::timeline_support::{click, says};

/// A click where `text` is drawn last.
pub fn click_last(window: &mut Window, text: &str) {
    let drawn = texts(&window.settle());
    let Some((place, _)) = drawn.iter().rfind(|(_, one)| one == text) else {
        panic!("{text:?} is not drawn: {drawn:?}");
    };
    let at = place.center();
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![press(at, true)]);
    window.send(vec![press(at, false)]);
    window.settle();
}

fn histogram(window: &mut Window) {
    click(window, "Histogram");
    read(window);
}

#[test]
fn the_histogram_has_every_value_in_a_bin_and_says_each_bin_in_words() {
    let mut window = metrics_window(vec![field("took")]);
    histogram(&mut window);
    assert_eq!(
        window.main.workbench().metrics().map(|one| one.shape()),
        Some(MetricsShape::Histogram)
    );
    says(
        &mut window,
        "took (ms): 100 values in 10 bins of 1 ms, from 0 to 10 ms; none below or above them.",
    );
    let tree = Tree::of(&window.settle());
    let plot = tree.one(Role::Figure);
    assert_eq!(name(plot), "Values of took (ms) per bin");
    let summary = plot.description().unwrap_or_default();
    assert!(
        summary.contains("In view: Bins 1 to 10 of 10, from 0 to 10 ms: 100 values"),
        "{summary}"
    );
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    says(&mut window, "Bin 1 of 10, from 0 to 1 ms: 10 values");
    window.send(vec![key(Key::ArrowRight)]);
    window.send(vec![key_with(Key::ArrowRight, Modifiers::SHIFT)]);
    says(&mut window, "Bins 2 to 3 of 10, from 1 to 3 ms: 20 values");
    let tree = Tree::of(&window.settle());
    assert_eq!(
        tree.one(Role::Figure).value(),
        Some("Bins 2 to 3 of 10, from 1 to 3 ms: 20 values")
    );
    // What is about the lines is not offered here.
    let text = window.text();
    for gone in ["p95", "List the records of", "Export"] {
        assert!(!text.contains(gone), "{gone:?} is in {text}");
    }
}

#[test]
fn values_outside_the_time_range_are_counted_apart() {
    let mut window = metrics_window(vec![field("took")]);
    let at =
        |seconds: i64| must(UtcTimestamp::from_unix(1_772_355_600 + seconds, 0).ok_or("no time"));
    let half_a_minute = must(TimeRange::new(at(0), at(30)));
    window.main.workbench_mut().set_metrics_choice(MetricsTab {
        series: vec![field("took")],
        range: Some(half_a_minute),
        ..MetricsTab::default()
    });
    read(&mut window);
    histogram(&mut window);
    says(&mut window, "took (ms): 50 values in 10 bins of 1 ms");
    says(
        &mut window,
        "50 values outside the time range are in no bin.",
    );
}

#[test]
fn the_series_shown_is_chosen_by_name_and_lines_come_back_as_they_were() {
    let mut window = metrics_window(vec![field("took"), crate::metrics::capture("half", "h")]);
    histogram(&mut window);
    // The last "half": the first is the metric's name in the form.
    click_last(&mut window, "half");
    says(
        &mut window,
        "half: 100 values in 10 bins of 5, from 0 to 50; none below or above them.",
    );
    click(&mut window, "Lines");
    says(&mut window, "200 values in 119 buckets of 500 ms.");
    let tree = Tree::of(&window.settle());
    assert_eq!(name(tree.one(Role::Figure)), "Metrics per time bucket");
}

#[test]
fn a_small_window_keeps_the_histogram_and_tab_reaches_its_controls() {
    let mut window = metrics_window(vec![field("took")]);
    histogram(&mut window);
    window.size = vec2(480.0, 320.0);
    let output = window.settle();
    let tree = Tree::of(&output);
    let Some(plot) = tree.one(Role::Figure).bounds() else {
        panic!("no plot: {}", all_text(&output));
    };
    assert!(plot.y1 - plot.y0 >= 40.0, "{plot:?}");
    assert!(plot.y1 <= 320.0 && plot.x1 <= 480.0, "{plot:?}");
    // The choices come first under the plot, and the totals scroll under
    // them; the plot says them too.
    let text = seen(&window, &output);
    assert!(text.iter().any(|one| one == "Histogram"), "{text:?}");
    let summary = tree.one(Role::Figure).description().unwrap_or_default();
    assert!(
        summary.starts_with("took (ms): 100 values in 10 bins of 1 ms"),
        "{summary}"
    );
    // At full size: in a small one the tab bar's close button shows no
    // mark, with the lines too.
    window.size = vec2(1200.0, 760.0);
    focus_plot(&mut window);
    let reached = reached_by_tab(&mut window);
    // The plot, then the choices right under it.
    let first: Vec<_> = reached
        .iter()
        .take(3)
        .map(|(role, name)| (*role, name.as_str()))
        .collect();
    assert_eq!(
        first,
        [
            (Role::Figure, "Values of took (ms) per bin"),
            (Role::Button, "Lines"),
            (Role::Button, "Histogram"),
        ]
    );
}

#[test]
fn a_metric_typed_in_the_form_keeps_its_series_when_the_histogram_is_chosen() {
    let mut window = crate::log_window::Window::with_config(crate::timeline_support::quick());
    let a =
        crate::timeline_support::open(&mut window, "a.log", &crate::metrics::values_log(100, 600));
    crate::timeline_support::choose(&mut window, a, crate::metrics::timed_profile());
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    click(&mut window, "such as Took");
    window.send(vec![Event::Text("took".to_owned())]);
    click(&mut window, "such as took");
    window.send(vec![Event::Text("took".to_owned())]);
    window.send(vec![key(Key::Enter)]);
    read(&mut window);
    says(&mut window, "100 values in 119 buckets of 500 ms.");
    histogram(&mut window);
    says(
        &mut window,
        "took (ms): 100 values in 10 bins of 1 ms, from 0 to 10 ms; none below or above them.",
    );
}

#[test]
fn an_idle_histogram_asks_for_no_frame() {
    let mut window = metrics_window(vec![field("took")]);
    histogram(&mut window);
    let output = window.send(Vec::new());
    let viewport = &output.viewport_output[&eframe::egui::ViewportId::ROOT];
    assert!(viewport.repaint_delay > std::time::Duration::from_secs(3_600));
}
