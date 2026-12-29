//! The Metrics chart on screen: opening it, the form and its errors,
//! several series, keys, hover, what the lines are made of, and room.

use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, ViewportId, vec2};
use logsy_analytics::{MetricSourceSpec, MetricSpec};
use logsy_app::{MetricsStage, MetricsTab, ReadingChoice, TabContent};

use crate::accessible::{Tree, name, reached_by_tab};
use crate::log_window::{Window, key, key_with};
use crate::support::{all_text, texts};
use crate::timeline_room::seen;
use crate::timeline_support::{choose, click, open, quick, says};

/// A profile for `2026-03-01 09:00:00.000 INFO took=12ms` lines in UTC, with
/// an integer field `took` in ms.
pub fn timed_profile() -> ReadingChoice {
    ReadingChoice {
        profile: Some(
            "schema_version = 1\nname = \"timed\"\n\
             [timestamp]\npattern = '^(?<timestamp>\\d{4}-\\d{2}-\\d{2} \\d{2}:\\d{2}:\\d{2}\\.\\d{3})'\n\
             format = \"%Y-%m-%d %H:%M:%S.%f\"\ntimezone = \"UTC\"\n\
             [[fields]]\nname = \"took\"\npattern = 'took=(?<took>\\d+)ms'\ntype = \"integer\"\nunit = \"ms\"\n"
                .to_owned(),
        ),
        ..ReadingChoice::default()
    }
}

/// `count` lines, one every `every` milliseconds from 09:00:00, `took` the
/// line's number modulo 10.
pub fn values_log(count: u32, every: u32) -> Vec<u8> {
    (0..count)
        .map(|index| {
            let at = index * every;
            format!(
                "2026-03-01 09:{:02}:{:02}.{:03} INFO took={}ms half={}\n",
                at / 60_000,
                at / 1_000 % 60,
                at % 1_000,
                index % 10,
                index % 10 * 5
            )
        })
        .collect::<String>()
        .into_bytes()
}

pub fn field(name: &str) -> MetricSpec {
    MetricSpec {
        name: name.to_owned(),
        source: MetricSourceSpec::Field {
            name: "took".to_owned(),
        },
        value_type: None,
        unit: None,
    }
}

pub fn capture(name: &str, group: &str) -> MetricSpec {
    MetricSpec {
        name: name.to_owned(),
        source: MetricSourceSpec::Capture {
            pattern: r"half=(?<h>\d+)".to_owned(),
            group: group.to_owned(),
        },
        value_type: Some("integer".to_owned()),
        unit: None,
    }
}

/// A window with `a.log` of 100 values, one every 600 ms: 59.4 s in 119
/// buckets of 500 ms, of which every sixth has none.
pub fn metrics_window(series: Vec<MetricSpec>) -> Window {
    let mut window = Window::with_config(quick());
    let a = open(&mut window, "a.log", &values_log(100, 600));
    choose(&mut window, a, timed_profile());
    window.ctx.enable_accesskit();
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    window.settle();
    window.main.workbench_mut().set_metrics_choice(MetricsTab {
        series,
        ..MetricsTab::default()
    });
    read(&mut window);
    window
}

/// Waits until reading has ended and nothing changes.
pub fn read(window: &mut Window) {
    let started = Instant::now();
    loop {
        let output = window.settle();
        let ended = window.main.workbench().metrics().is_some_and(|one| {
            !matches!(one.stage(), MetricsStage::Waiting | MetricsStage::Reading)
        });
        if ended {
            window.settle();
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "not read: {}",
            all_text(&output)
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Gives the plot the keyboard with a click.
pub fn focus_plot(window: &mut Window) {
    let plot = Tree::of(&window.settle()).one(Role::Figure).bounds();
    let Some(plot) = plot else {
        panic!("the plot is nowhere");
    };
    let at = eframe::egui::pos2(plot.x0 as f32 + 3.0, ((plot.y0 + plot.y1) / 2.0) as f32);
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![crate::log_window::press(at, true)]);
    window.send(vec![crate::log_window::press(at, false)]);
    window.settle();
}

#[test]
fn ctrl_l_shows_the_one_tab_and_a_metric_typed_in_the_form_is_charted() {
    let mut window = Window::with_config(quick());
    let a = open(&mut window, "a.log", &values_log(100, 600));
    choose(&mut window, a, timed_profile());
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    says(
        &mut window,
        "A metric is a number in each event, such as took=12ms.",
    );
    click(&mut window, "such as Took");
    window.send(vec![Event::Text("took".to_owned())]);
    click(&mut window, "such as took");
    window.send(vec![Event::Text("took".to_owned())]);
    window.send(vec![key(Key::Enter)]);
    read(&mut window);
    says(&mut window, "100 values in 119 buckets of 500 ms.");
    // Ctrl + L shows the same tab again.
    let first = window.main.workbench().session().tabs()[0].id();
    window.main.workbench_mut().session_mut().activate(first);
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    window.settle();
    let session = window.main.workbench().session();
    assert_eq!(session.tabs().len(), 2);
    assert_eq!(session.active(), Some(session.tabs()[1].id()));
}

#[test]
fn an_error_is_shown_right_after_the_input_that_caused_it() {
    let mut window = metrics_window(vec![field("took"), capture("half", "other")]);
    says(
        &mut window,
        "Metric 2 cannot be used; the error is under its inputs.",
    );
    let drawn = texts(&window.settle());
    let error = drawn.iter().find(|(_, text)| {
        text.starts_with(
            "Error in the capture group of metric 2: the pattern has no capture group named \
                 `other`",
        )
    });
    let Some((error, _)) = error else {
        panic!("no error: {drawn:?}");
    };
    // The second row's group field holds "other"; the error is on the line
    // right under it.
    // The row of metric 2 starts with its number.
    let group = drawn.iter().rfind(|(_, text)| text == "2.");
    let Some((group, _)) = group else {
        panic!("no second row: {drawn:?}");
    };
    let below = error.min.y - group.max.y;
    assert!(
        (0.0..30.0).contains(&below),
        "{error:?} is not right under {group:?}"
    );
    let tree = Tree::of(&window.settle());
    let spoken = tree.all(Role::Label).into_iter().map(name);
    assert!(
        spoken
            .clone()
            .any(|one| one.starts_with("Error in the capture group")),
        "{:?}",
        spoken.collect::<Vec<_>>()
    );
}

#[test]
fn the_plot_sums_up_every_series_in_view() {
    let mut window = metrics_window(vec![field("took"), capture("half", "h")]);
    let tree = Tree::of(&window.settle());
    let summary = tree.one(Role::Figure).description().unwrap_or_default();
    assert!(
        summary.starts_with(
            "200 values in 119 buckets of 500 ms. In view: Buckets 1 to 119 of 119: \
             2026-03-01 09:00:00 to 09:00:59.500 UTC. took (ms): 100 values, smallest 0, \
             largest 9"
        ),
        "{summary}"
    );
    assert!(
        summary.contains("half: 100 values, smallest 0, largest 45"),
        "{summary}"
    );
}

#[test]
fn arrows_give_every_series_values_and_the_percentile_its_method_and_bound() {
    let mut window = metrics_window(vec![field("took"), capture("half", "h")]);
    says(&mut window, "200 values in 119 buckets of 500 ms.");
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    says(
        &mut window,
        "Bucket 1 of 119: 2026-03-01 09:00:00 to 09:00:00.500 UTC",
    );
    says(
        &mut window,
        "took (ms): 1 value, smallest 0, largest 0, mean 0",
    );
    says(&mut window, "half: 1 value, smallest 0, largest 0, mean 0");
    // Bucket 6, 09:00:02.500 to :03, has no value.
    for _ in 0..5 {
        window.send(vec![key(Key::ArrowRight)]);
    }
    says(&mut window, "Bucket 6 of 119");
    says(&mut window, "took (ms): no value");
    click(&mut window, "p95");
    says(
        &mut window,
        "Aggregated: each point is the p95 of a 500 ms bucket, a DDSketch estimate, within ±1% \
         of the exact value.",
    );
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    says(
        &mut window,
        "p95 about 0 (DDSketch estimate, within ±1% of the exact value)",
    );
    // The plot says the same.
    let tree = Tree::of(&window.settle());
    let plot = tree.one(Role::Figure);
    assert_eq!(name(plot), "Metrics per time bucket");
    let value = plot.value().unwrap_or_default();
    assert!(value.contains("half: 1 value"), "{value}");
    // Both series are in the legend, by name and unit.
    says(&mut window, "took (ms)");
    let legend: Vec<_> = texts(&window.settle())
        .into_iter()
        .filter(|(_, text)| text == "half")
        .collect();
    assert!(!legend.is_empty());
}

#[test]
fn zoom_pan_and_hover_follow_the_keys_and_the_pointer() {
    let mut window = metrics_window(vec![field("took")]);
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    let shown = |window: &Window| {
        window
            .main
            .workbench()
            .metrics()
            .map(|one| one.window().range())
    };
    window.send(vec![key(Key::Plus)]);
    window.settle();
    assert_eq!(shown(&window), Some(0..59));
    window.send(vec![key(Key::PageDown)]);
    window.settle();
    assert_eq!(shown(&window), Some(59..118));
    window.send(vec![key(Key::Num0)]);
    window.settle();
    assert_eq!(shown(&window), Some(0..119));
    let plot = Tree::of(&window.settle()).one(Role::Figure).bounds();
    let Some(plot) = plot else {
        panic!("no plot");
    };
    let at = eframe::egui::pos2(plot.x0 as f32 + 2.0, ((plot.y0 + plot.y1) / 2.0) as f32);
    window.send(vec![Event::PointerMoved(at)]);
    says(
        &mut window,
        "Under the pointer: 2026-03-01 09:00:00 to 09:00:00.500 UTC: took (ms) 1 value",
    );
    window.send(vec![Event::PointerGone]);
    let text = window.text();
    assert!(!text.contains("Under the pointer"), "{text}");
}

#[test]
fn downsampled_values_and_different_units_are_said() {
    let mut window = Window::with_config(quick());
    // 2,000 values in 20 s: 200 buckets of 100 ms, ten values each.
    let a = open(&mut window, "a.log", &values_log(2_000, 10));
    choose(&mut window, a, timed_profile());
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    window.settle();
    let mut units = capture("half", "h");
    units.unit = Some("count".to_owned());
    window.main.workbench_mut().set_metrics_choice(MetricsTab {
        series: vec![field("took"), units],
        ..MetricsTab::default()
    });
    read(&mut window);
    says(
        &mut window,
        "took (ms): downsampled, 2,000 values drawn as 400 points, the smallest and largest of \
         each 100 ms bucket.",
    );
    says(
        &mut window,
        "The metrics have different units, which share one axis.",
    );
    click(&mut window, "Mean");
    says(
        &mut window,
        "Aggregated: each point is the exact mean of a 100 ms bucket.",
    );
}

#[test]
fn tab_reaches_every_control_and_shows_focus() {
    let mut window = metrics_window(vec![capture("half", "h")]);
    focus_plot(&mut window);
    let reached = reached_by_tab(&mut window);
    let names: Vec<_> = reached.iter().map(|(_, name)| name.as_str()).collect();
    for expected in [
        "Metrics per time bucket",
        "Chart again",
        "How sources are read",
        "Name of metric 1",
        "Where metric 1 comes from",
        "Regular expression of metric 1",
        "Capture group of metric 1",
        "Type of metric 1",
        "Unit of metric 1",
        "Remove metric 1",
        "Add a metric",
        "Chart",
        "Chart this range",
        "Whole time",
        "Values",
        "p99",
    ] {
        assert!(names.contains(&expected), "{expected} is not in {names:?}");
    }
}

#[test]
fn enter_in_a_field_charts_and_does_not_move_the_cursor() {
    let mut window = metrics_window(vec![field("took")]);
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    window.settle();
    click(&mut window, "such as ms");
    window.send(vec![Event::Text("s".to_owned())]);
    window.send(vec![key(Key::Enter)]);
    read(&mut window);
    // The unit contradicts the field's: the source is not read for it.
    says(
        &mut window,
        "took is not read from a.log: the metric's unit `s` differs",
    );
    let cursor = window
        .main
        .workbench()
        .metrics()
        .and_then(|one| one.selection().cursor());
    assert_eq!(cursor, None);
}

#[test]
fn chart_is_in_view_without_scrolling_when_the_tab_opens() {
    let mut window = Window::with_config(quick());
    let a = open(&mut window, "a.log", &values_log(100, 600));
    choose(&mut window, a, timed_profile());
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    let output = window.settle();
    let text = seen(&window, &output);
    assert!(text.iter().any(|one| one == "Chart"), "{text:?}");
    assert!(text.iter().any(|one| one == "Add a metric"), "{text:?}");
    // Charted, the form keeps Chart in view above the chart.
    window.main.workbench_mut().set_metrics_choice(MetricsTab {
        series: vec![field("took")],
        ..MetricsTab::default()
    });
    read(&mut window);
    window.size = vec2(1280.0, 760.0);
    let output = window.settle();
    let text = seen(&window, &output);
    assert!(text.iter().any(|one| one == "Chart"), "{text:?}");
}

#[test]
fn many_sources_and_a_small_window_keep_the_plot_in_view() {
    let mut window = Window::with_config(quick());
    for index in 0..37 {
        let name = format!("file-{index:02}.log");
        let source = open(&mut window, &name, &values_log(3, 600));
        choose(&mut window, source, timed_profile());
    }
    window.ctx.enable_accesskit();
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    window.settle();
    window.main.workbench_mut().set_metrics_choice(MetricsTab {
        series: vec![field("took")],
        ..MetricsTab::default()
    });
    read(&mut window);
    window.size = vec2(480.0, 320.0);
    let output = window.settle();
    let tree = Tree::of(&output);
    let plot = tree.one(Role::Figure).bounds();
    let Some(plot) = plot else {
        panic!("no plot");
    };
    assert!(plot.y1 - plot.y0 >= 40.0, "{plot:?}");
    assert!(plot.y1 <= 320.0 && plot.x1 <= 480.0, "{plot:?}");
    let text = seen(&window, &output);
    assert!(
        text.iter().any(|one| one.contains("Times are UTC")),
        "{text:?}"
    );
}

#[test]
fn hostile_names_are_shown_safely() {
    let mut window = Window::with_config(quick());
    open(&mut window, "evil\u{202e}gol.txt.log", b"x\n");
    let a = open(&mut window, "a.log", &values_log(3, 600));
    choose(&mut window, a, timed_profile());
    window.ctx.enable_accesskit();
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    window.settle();
    window.main.workbench_mut().set_metrics_choice(MetricsTab {
        series: vec![field("took")],
        ..MetricsTab::default()
    });
    read(&mut window);
    says(&mut window, "gol.txt.log is not read");
    let output = window.settle();
    let bad: Vec<_> = texts(&output)
        .into_iter()
        .map(|(_, text)| text)
        .filter(|text| text.contains(['\u{202e}', '\u{0007}', '\u{0000}']))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn an_idle_chart_asks_for_no_frame() {
    let mut window = metrics_window(vec![field("took")]);
    let output = window.send(Vec::new());
    let viewport = &output.viewport_output[&ViewportId::ROOT];
    assert!(viewport.repaint_delay > Duration::from_secs(3_600));
}

#[test]
fn the_menus_show_either_chart_with_the_pointer_or_the_keys() {
    let mut window = Window::with_config(quick());
    let a = open(&mut window, "a.log", &values_log(3, 600));
    choose(&mut window, a, timed_profile());
    window.ctx.enable_accesskit();
    let shown = |window: &Window| {
        let session = window.main.workbench().session();
        let tab = session.active().and_then(|tab| session.tab(tab));
        match tab.map(|tab| tab.content()) {
            Some(TabContent::Metrics(_)) => "Metrics",
            Some(_) | None => "other",
        }
    };
    crate::tabs::use_menu(&mut window, "Analyze", "Metrics chart");
    assert_eq!(shown(&window), "Metrics");
    // The Events chart is above the tab, which stays.
    crate::tabs::use_menu(&mut window, "View", "Events chart");
    assert!(window.main.workbench().is_frequency_shown());
    assert_eq!(shown(&window), "Metrics");
    // From the keyboard: F10 goes to the menu bar, Right to Analyze, Down
    // opens it, Down to an entry, Enter shows it.
    let first = window.main.workbench().session().tabs()[0].id();
    window.main.workbench_mut().session_mut().activate(first);
    window.settle();
    window.send(vec![key(Key::F10)]);
    let mut reached = false;
    for _ in 0..7 {
        if Tree::of(&window.settle()).focus() == (Role::MenuItem, "Analyze".to_owned()) {
            reached = true;
            break;
        }
        window.send(vec![key(Key::ArrowRight)]);
    }
    assert!(reached, "Right never reaches Analyze");
    for _ in 0..8 {
        window.send(vec![key(Key::ArrowDown)]);
        if Tree::of(&window.settle()).focus().1 == "Metrics chart" {
            break;
        }
    }
    let output = window.settle();
    let tree = Tree::of(&output);
    assert_eq!(tree.focus(), (Role::MenuItem, "Metrics chart".to_owned()));
    // The entry shows that it has the keyboard.
    let Some(bounds) = tree.focus_bounds() else {
        panic!("the entry is nowhere");
    };
    assert!(crate::accessible::has_visible_mark(&output, bounds));
    window.send(vec![key(Key::Enter)]);
    window.settle();
    assert_eq!(shown(&window), "Metrics");
}

#[test]
fn the_events_strip_waits_for_the_other_tabs_and_the_columns_keep_their_names() {
    let mut window = Window::with_config(quick());
    let a = open(&mut window, "a.log", &values_log(100, 600));
    choose(&mut window, a, timed_profile());
    crate::frequency::show_events(&mut window);
    says(&mut window, "Expand");
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    window.settle();
    assert!(
        !window.text().contains("Expand"),
        "the strip is on the Metrics tab"
    );
    click(&mut window, "such as Took");
    window.send(vec![Event::Text("took".to_owned())]);
    let drawn = crate::support::texts(&window.settle());
    let place = |text: &str| {
        let found = drawn.iter().find(|(_, one)| one == text);
        found
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("no {text:?}: {drawn:?}"))
    };
    // The name of the column stays over what is typed under it.
    let heading = place("Name");
    let typed = place("took");
    assert!(heading.max.y <= typed.min.y, "{heading:?} {typed:?}");
    assert!(
        (heading.min.x - typed.min.x).abs() <= 12.0,
        "{heading:?} {typed:?}"
    );
    crate::tabs::click_on(&mut window, "a.log", 0);
    says(&mut window, "Expand");
}
