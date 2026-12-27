//! The heatmap of a series on screen: its cells per time bucket and
//! value bin, the shades named with their counts, the counts of the chosen
//! buckets in words, and room.

use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers, ViewportId, vec2};
use logsy_app::MetricsShape;

use crate::accessible::{Tree, name};
use crate::log_window::{key, key_with};
use crate::metrics::{capture, field, focus_plot, metrics_window, read};
use crate::support::all_text;
use crate::timeline_room::seen;
use crate::timeline_support::{click, says};

fn heatmap(window: &mut crate::log_window::Window) {
    click(window, "Heatmap");
    read(window);
}

#[test]
fn the_heatmap_counts_every_value_per_bucket_and_bin_in_words() {
    let mut window = metrics_window(vec![field("took")]);
    heatmap(&mut window);
    assert_eq!(
        window.main.workbench().metrics().map(|one| one.shape()),
        Some(MetricsShape::Heatmap)
    );
    says(
        &mut window,
        "took (ms): 100 values in 119 buckets of 500 ms and 10 bins of 1 ms, from 0 to 10 ms; \
         none below or above the bins.",
    );
    // The shades are named with the counts they stand for.
    says(&mut window, "1 value per cell");
    let tree = Tree::of(&window.settle());
    let plot = tree.one(Role::Figure);
    assert_eq!(name(plot), "Values of took (ms) per time bucket and bin");
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    says(
        &mut window,
        "Bucket 1 of 119: 2026-03-01 09:00:00 to 09:00:00.500 UTC: 1 value; from 0 to 1 ms: 1",
    );
    window.send(vec![key_with(Key::ArrowRight, Modifiers::SHIFT)]);
    window.send(vec![key_with(Key::ArrowRight, Modifiers::SHIFT)]);
    let chosen = "Buckets 1 to 3 of 119: 2026-03-01 09:00:00 to 09:00:01.500 UTC: 3 values; \
                  from 0 to 1 ms: 1, from 1 to 2 ms: 1, from 2 to 3 ms: 1";
    says(&mut window, chosen);
    let tree = Tree::of(&window.settle());
    assert_eq!(tree.one(Role::Figure).value(), Some(chosen));
    // A bucket without values says so.
    for _ in 0..3 {
        window.send(vec![key(Key::ArrowRight)]);
    }
    says(&mut window, "Bucket 6 of 119");
    says(&mut window, "UTC: no value");
}

#[test]
fn the_heatmap_and_the_lines_share_the_chosen_buckets() {
    let mut window = metrics_window(vec![field("took"), capture("half", "h")]);
    heatmap(&mut window);
    crate::distributions::click_last(&mut window, "half");
    says(
        &mut window,
        "half: 100 values in 119 buckets of 500 ms and 10 bins of 5",
    );
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    click(&mut window, "Lines");
    says(
        &mut window,
        "Bucket 1 of 119: 2026-03-01 09:00:00 to 09:00:00.500 UTC",
    );
}

#[test]
fn a_small_window_keeps_the_heatmap_and_an_idle_one_asks_for_no_frame() {
    let mut window = metrics_window(vec![field("took")]);
    heatmap(&mut window);
    window.size = vec2(480.0, 320.0);
    let output = window.settle();
    let tree = Tree::of(&output);
    let Some(plot) = tree.one(Role::Figure).bounds() else {
        panic!("no plot: {}", all_text(&output));
    };
    assert!(plot.y1 - plot.y0 >= 40.0, "{plot:?}");
    assert!(plot.y1 <= 320.0 && plot.x1 <= 480.0, "{plot:?}");
    let text = seen(&window, &output);
    assert!(text.iter().any(|one| one == "Heatmap"), "{text:?}");
    let output = window.send(Vec::new());
    let viewport = &output.viewport_output[&ViewportId::ROOT];
    assert!(viewport.repaint_delay > std::time::Duration::from_secs(3_600));
}

#[test]
fn values_outside_the_time_range_are_in_no_cell() {
    let mut window = metrics_window(vec![field("took")]);
    let at = |seconds: i64| {
        crate::support::must(
            logsy_parser::UtcTimestamp::from_unix(1_772_355_600 + seconds, 0).ok_or("no time"),
        )
    };
    let half_a_minute = crate::support::must(logsy_parser::TimeRange::new(at(0), at(30)));
    window
        .main
        .workbench_mut()
        .set_metrics_choice(logsy_app::MetricsTab {
            series: vec![field("took")],
            range: Some(half_a_minute),
            ..logsy_app::MetricsTab::default()
        });
    read(&mut window);
    heatmap(&mut window);
    says(
        &mut window,
        "took (ms): 50 values in 150 buckets of 200 ms and 10 bins of 1 ms",
    );
    says(
        &mut window,
        "50 values outside the time range are in no bin.",
    );
}
