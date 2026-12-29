//! Exporting a chart from its screen: the folder field, the picture
//! of the chart as the screen draws it, and how the export ends.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use eframe::egui::{
    Color32, ColorImage, Event, FullOutput, Key, ScreenshotCallback, ViewportCommand, ViewportId,
    vec2,
};
use logsy_app::{ChartExportStage, ExportedChart};

use crate::accessible::Tree;
use crate::frequency::{events_window, expand, focus_plot};
use crate::log_window::{Window, key, key_with};
use crate::support::{all_text, must};
use crate::timeline_support::click;

const FIELD: &str = "New folder to export the chart to";

/// The Events chart expanded, with Export… open.
fn export_window() -> Window {
    let mut window = events_window();
    expand(&mut window);
    click(&mut window, "Export…");
    window
}

/// The screenshots the frame asked for.
fn screenshots(output: &FullOutput) -> Vec<ScreenshotCallback> {
    let root = output.viewport_output.get(&ViewportId::ROOT);
    let commands = root.into_iter().flat_map(|one| one.commands.iter());
    commands
        .filter_map(|command| match command {
            ViewportCommand::Screenshot(callback) => Some(callback.clone()),
            _ => None,
        })
        .collect()
}

/// Tabs until the control named `name` has the keyboard.
fn tab_to(window: &mut Window, name: &str) {
    for _ in 0..80 {
        if Tree::of(&window.settle()).focus().1 == name {
            return;
        }
        window.send(vec![key(Key::Tab)]);
    }
    panic!("Tab never reaches {name}");
}

/// Types `path` into the export field and presses Enter. Returns the
/// screenshots asked for meanwhile.
fn enter_folder(window: &mut Window, path: &Path) -> Vec<ScreenshotCallback> {
    tab_to(window, FIELD);
    let text = path.to_string_lossy().into_owned();
    let mut asked = Vec::new();
    for event in [Event::Text(text), key(Key::Enter)] {
        asked.extend(screenshots(&window.send(vec![event])));
    }
    asked.extend(screenshots(&window.settle()));
    asked
}

/// A screen of the window's size in pixels, all of one colour.
fn screen(window: &Window) -> Arc<ColorImage> {
    let scale = window.ctx.pixels_per_point();
    let size = [
        (window.size.x * scale) as usize,
        (window.size.y * scale) as usize,
    ];
    Arc::new(ColorImage::filled(size, Color32::from_rgb(1, 2, 3)))
}

fn wait_for_export(window: &mut Window) -> ChartExportStage {
    let started = Instant::now();
    loop {
        let output = window.settle();
        let export = window.main.workbench().chart_export();
        if let Some(export) = export.filter(|one| one.stage() != &ChartExportStage::Exporting) {
            return export.stage().clone();
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "no export: {}",
            all_text(&output)
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn about(folder: &Path) -> String {
    must(fs::read_to_string(folder.join("about.csv")))
}

#[test]
fn the_chosen_buckets_are_exported_with_a_picture_of_the_chart() {
    let mut window = export_window();
    focus_plot(&mut window);
    window.send(vec![key_with(
        Key::ArrowRight,
        eframe::egui::Modifiers::SHIFT,
    )]);
    let chosen = window
        .main
        .workbench()
        .frequency()
        .and_then(|one| one.selection().stretch());
    assert_eq!(chosen.map(|stretch| stretch.len()), Some(2));
    let destination = window.folder.0.join("events export");
    let asked = enter_folder(&mut window, &destination);
    assert_eq!(asked.len(), 1, "one picture");
    // Enter in the field acts on the field only.
    assert!(window.main.workbench().chart_records().is_none());
    // Nothing is written before the picture is there.
    assert!(window.main.workbench().chart_export().is_none());
    let text = all_text(&window.settle());
    assert!(text.contains("Taking the picture of the chart"), "{text}");
    let screen = screen(&window);
    for callback in asked {
        callback.complete(Arc::clone(&screen));
    }
    assert_eq!(
        wait_for_export(&mut window),
        ChartExportStage::Exported { rows: 2 }
    );
    let text = all_text(&window.settle());
    assert!(text.contains("Exported 2 rows of numbers to"), "{text}");

    let png = must(fs::File::open(destination.join("chart.png")));
    let mut reader = must(png::Decoder::new(std::io::BufReader::new(png)).read_info());
    let mut pixels = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = must(reader.next_frame(&mut pixels));
    // The chart and its legend: most of the width, beside the numbers of
    // the chosen buckets, and part of the height.
    let scale = window.ctx.pixels_per_point();
    assert!(
        f64::from(info.width) > 0.6 * f64::from(window.size.x * scale),
        "{info:?}"
    );
    assert!(
        f64::from(info.height) < f64::from(window.size.y * scale),
        "{info:?}"
    );
    assert_eq!(&pixels[..4], [1, 2, 3, 255]);
    // From the top of the chart down to the legend under it, at least.
    let output = window.settle();
    let plot = Tree::of(&output).one(Role::Figure).bounds();
    let drawn = crate::support::texts(&output);
    let legend = drawn.iter().find(|(_, text)| text == "Debug and trace");
    let (Some(plot), Some((legend, _))) = (plot, legend) else {
        panic!("no plot or legend");
    };
    let reach = (f64::from(legend.max.y) - plot.y0) * f64::from(scale);
    assert!(f64::from(info.height) >= reach, "{info:?} {reach}");
    let about = about(&destination);
    assert!(about.contains("picture,chart.png\r\n"), "{about}");
    assert!(
        about.contains("picture_drawn,\"Aggregated: each bar is the exact number"),
        "{about}"
    );
    assert!(
        about.contains("numbers are those of the 2 buckets chosen"),
        "{about}"
    );
    assert!(about.contains("buckets,2\r\n"), "{about}");
}

#[test]
fn without_a_picture_the_numbers_are_exported_at_once() {
    let mut window = export_window();
    tab_to(&mut window, "With a picture");
    window.send(vec![key(Key::Space)]);
    let destination = window.folder.0.join("numbers");
    let asked = enter_folder(&mut window, &destination);
    assert!(asked.is_empty(), "no picture");
    assert!(matches!(
        wait_for_export(&mut window),
        ChartExportStage::Exported { .. }
    ));
    assert!(destination.join("data.csv").exists());
    assert!(!destination.join("chart.png").exists());
    assert!(!about(&destination).contains("picture"));
}

#[test]
fn a_cancelled_picture_exports_nothing_even_when_it_arrives() {
    let mut window = export_window();
    let destination = window.folder.0.join("cancelled");
    let asked = enter_folder(&mut window, &destination);
    assert_eq!(asked.len(), 1);
    tab_to(&mut window, "Cancel the export");
    window.send(vec![key(Key::Enter)]);
    let screen = screen(&window);
    for callback in asked {
        callback.complete(Arc::clone(&screen));
    }
    for _ in 0..20 {
        window.settle();
    }
    assert!(window.main.workbench().chart_export().is_none());
    assert!(!destination.exists());
}

#[test]
fn a_failed_export_says_why_and_the_metrics_tab_does_not_show_it() {
    let mut window = export_window();
    let mine = window.folder.0.join("mine");
    must(fs::create_dir(&mine));
    tab_to(&mut window, "With a picture");
    window.send(vec![key(Key::Space)]);
    enter_folder(&mut window, &mine);
    assert!(matches!(
        wait_for_export(&mut window),
        ChartExportStage::Failed(_)
    ));
    let text = all_text(&window.settle());
    assert!(text.contains("The chart was not exported:"), "{text}");
    assert!(text.contains("already exists"), "{text}");
    let export = window.main.workbench().chart_export();
    assert_eq!(export.map(|one| one.chart()), Some(ExportedChart::Events));
    // The Metrics tab has an export of its own, which this is not; the
    // Events chart above it, which says it, is hidden.
    click(&mut window, "Hide");
    window.send(vec![key_with(Key::L, eframe::egui::Modifiers::CTRL)]);
    let text = all_text(&window.settle());
    assert!(text.contains("Metrics"), "{text}");
    assert!(!text.contains("The chart was not exported"), "{text}");
}

#[test]
fn in_a_small_window_tab_brings_the_export_into_view() {
    let mut window = export_window();
    // In the smallest window the chart is only its header, and the export
    // says why it cannot be made.
    window.size = vec2(480.0, 320.0);
    let tree = Tree::of(&window.settle());
    let said = tree.all(Role::Label).into_iter();
    let said: Vec<_> = said
        .filter_map(|node| node.value().map(str::to_owned))
        .collect();
    let why = "The chart has no room to be drawn: make the window taller to export it.";
    assert!(said.iter().any(|one| one == why), "{said:?}");
    window.size = vec2(640.0, 480.0);
    for name in [FIELD, "Export", "With a picture"] {
        tab_to(&mut window, name);
        let output = window.settle();
        let tree = Tree::of(&output);
        let Some(bounds) = tree.focus_bounds() else {
            panic!("{name} is nowhere");
        };
        assert!(
            bounds.min.y >= 0.0 && bounds.max.y <= 480.0 && bounds.max.x <= 640.0,
            "{name}: {bounds:?}"
        );
        if name == FIELD {
            assert_eq!(tree.focus().0, Role::TextInput);
        }
    }
}

#[test]
fn the_metrics_picture_says_that_its_values_are_downsampled() {
    use eframe::egui::Modifiers;
    use logsy_app::MetricsTab;

    use crate::metrics::{field, read, timed_profile, values_log};
    use crate::timeline_support::{choose, open, quick};

    let mut window = Window::with_config(quick());
    // 2,000 values in 20 s: 200 buckets of 100 ms, ten values each.
    let a = open(&mut window, "a.log", &values_log(2_000, 10));
    choose(&mut window, a, timed_profile());
    window.ctx.enable_accesskit();
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    window.settle();
    window.main.workbench_mut().set_metrics_choice(MetricsTab {
        series: vec![field("took"), field("again")],
        ..MetricsTab::default()
    });
    read(&mut window);
    let destination = window.folder.0.join("metrics");
    let asked = enter_folder(&mut window, &destination);
    assert_eq!(asked.len(), 1);
    let screen = screen(&window);
    for callback in asked {
        callback.complete(Arc::clone(&screen));
    }
    assert_eq!(
        wait_for_export(&mut window),
        ChartExportStage::Exported { rows: 400 }
    );
    for part in ["chart_1", "chart_2"] {
        let folder = destination.join(part);
        let about = about(&folder);
        assert!(
            about.contains("took (ms): downsampled, 2,000 values drawn as 400 points"),
            "{about}"
        );
        assert!(
            about.contains("The picture shows the 200 buckets exported."),
            "{about}"
        );
        assert!(folder.join("chart.png").exists());
    }
    assert_eq!(
        window
            .main
            .workbench()
            .chart_export()
            .map(|one| one.chart()),
        Some(ExportedChart::Metrics)
    );
    // The Events chart does not claim it; it is shown over a log, not on
    // the Metrics tab.
    crate::tabs::click_on(&mut window, "a.log", 0);
    crate::frequency::show_events(&mut window);
    expand(&mut window);
    click(&mut window, "Export…");
    let text = all_text(&window.settle());
    assert!(text.contains("Debug and trace"), "the Events chart: {text}");
    assert!(!text.contains("rows of numbers"), "{text}");
}

#[test]
fn the_picture_of_a_count_with_a_query_says_what_its_line_is() {
    let mut window = export_window();
    window
        .main
        .workbench_mut()
        .set_frequency_choice(logsy_app::FrequencyChoice {
            query: Some(logsy_app::SearchInput {
                text: "INFO".to_owned(),
                ..logsy_app::SearchInput::default()
            }),
            ..logsy_app::FrequencyChoice::default()
        });
    crate::frequency::counted(&mut window);
    let destination = window.folder.0.join("with a query");
    let asked = enter_folder(&mut window, &destination);
    let screen = screen(&window);
    for callback in asked {
        callback.complete(Arc::clone(&screen));
    }
    assert!(matches!(
        wait_for_export(&mut window),
        ChartExportStage::Exported { .. }
    ));
    let about = about(&destination);
    assert!(about.contains("query_1,INFO\r\n"), "{about}");
    assert!(
        about.contains("by severity, and the line counts the events that match the query;"),
        "{about}"
    );
}
