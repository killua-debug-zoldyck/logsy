//! The Events chart above the log (UI redesign phase 7): Ctrl+E shows it and
//! gives it the keyboard, a strip that expands and a splitter, hiding it,
//! choosing that never moves the log, "Go to", Enter, Range… and the
//! smallest window.

use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers, Pos2, Rect, vec2};
use logsy_app::FrequencyStage;
use logsy_parser::BuiltinProfile;

use crate::accessible::{Tree, name};
use crate::frequency::{counted, events_window, expand, focus_plot, show_events};
use crate::log_window::{Window, key, key_with};
use crate::tabs::use_menu;
use crate::timeline_support::{choice, choose, click, json_log, open, says, two_logs};
use logsy_app::ui::sizes;

const CTRL: Modifiers = Modifiers::CTRL;

/// Where the rows of the log are.
fn log_bounds(tree: &Tree) -> Rect {
    let log = tree.all(Role::ListBox).into_iter();
    let log = log.into_iter().find(|node| name(node).starts_with("Log "));
    let Some(bounds) = log.and_then(|node| node.bounds()) else {
        panic!("the log is not drawn");
    };
    Rect::from_min_max(
        eframe::egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
        eframe::egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
    )
}

fn shown(window: &Window) -> bool {
    window.main.workbench().is_frequency_shown()
}

fn focus(window: &mut Window) -> (Role, String) {
    Tree::of(&window.settle()).focus()
}

#[test]
fn ctrl_e_from_the_log_shows_the_chart_above_it_without_a_tab_and_gives_it_the_keyboard() {
    let (mut window, ..) = two_logs(crate::timeline_support::quick(), 20);
    window.ctx.enable_accesskit();
    let tabs = window.main.workbench().session().tabs().len();
    let active = window.main.workbench().session().active();
    assert!(!shown(&window), "off until asked");
    window.send(vec![key_with(Key::E, CTRL)]);
    // While nothing is counted, the button that expands it has the keyboard.
    assert_eq!(focus(&mut window).1, "Expand the Events chart");
    counted(&mut window);
    says(&mut window, "40 events in 196 buckets of 200 ms.");
    let session = window.main.workbench().session();
    assert_eq!(session.tabs().len(), tabs);
    assert_eq!(session.active(), active);
    let tree = Tree::of(&window.settle());
    let plot = tree.one(Role::Figure).bounds();
    let log = log_bounds(&tree);
    assert!(
        plot.is_some_and(|plot| plot.y1 as f32 <= log.min.y),
        "{plot:?} {log:?}"
    );
    // Again, once there is a plot: it has the keyboard.
    window.send(vec![key_with(Key::E, CTRL)]);
    assert_eq!(
        focus(&mut window),
        (Role::Figure, "Events per time bucket".to_owned())
    );
}

#[test]
fn ctrl_e_from_a_list_moves_the_keyboard_to_the_chart() {
    let mut window = events_window();
    window.send(vec![key_with(Key::B, CTRL)]);
    assert_ne!(focus(&mut window).0, Role::Figure);
    window.send(vec![key_with(Key::E, CTRL)]);
    assert_eq!(focus(&mut window).0, Role::Figure);
}

#[test]
fn ctrl_e_does_nothing_behind_a_dialog() {
    let (mut window, ..) = two_logs(crate::timeline_support::quick(), 20);
    window.ctx.enable_accesskit();
    window.send(vec![key_with(Key::G, CTRL)]);
    says(&mut window, "Go to");
    window.send(vec![key_with(Key::E, CTRL)]);
    window.settle();
    assert!(!shown(&window));
}

#[test]
fn the_hide_button_and_the_view_menu_hide_it_and_its_counts_stay() {
    let mut window = events_window();
    click(&mut window, "Hide");
    assert!(!shown(&window));
    let text = window.text();
    assert!(!text.contains("Times are UTC."), "{text}");
    use_menu(&mut window, "View", "Events chart");
    assert!(shown(&window));
    let stage = window
        .main
        .workbench()
        .frequency()
        .map(|one| one.stage().clone());
    assert_eq!(stage, Some(FrequencyStage::Counted));
    use_menu(&mut window, "View", "Hide the Events chart");
    assert!(!shown(&window));
}

#[test]
fn the_strip_expands_and_shrinks_and_the_splitter_keys_change_its_height() {
    let mut window = events_window();
    let text = window.text();
    assert!(
        !text.contains("Count events that match"),
        "a strip has no options"
    );
    let plot_height = |window: &mut Window| {
        let tree = Tree::of(&window.settle());
        let bounds = tree.one(Role::Figure).bounds();
        bounds.map_or(0.0, |plot| plot.y1 - plot.y0)
    };
    let strip = plot_height(&mut window);
    expand(&mut window);
    says(&mut window, "Count events that match");
    says(&mut window, "Information");
    assert!(plot_height(&mut window) > strip);
    click(&mut window, "Shrink");
    says(&mut window, "Expand");
    // The splitter, from the keyboard.
    let splitter = |window: &mut Window| {
        let tree = Tree::of(&window.settle());
        let node = tree.one(Role::Splitter);
        (node.value().map(str::to_owned), node.bounds())
    };
    let (before, bounds) = splitter(&mut window);
    let Some(bounds) = bounds else {
        panic!("the splitter is not drawn");
    };
    let at = eframe::egui::pos2(
        bounds.x0 as f32 + 20.0,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    window.send(vec![eframe::egui::Event::PointerMoved(at)]);
    window.send(vec![crate::log_window::press(at, true)]);
    window.send(vec![crate::log_window::press(at, false)]);
    assert_eq!(focus(&mut window).0, Role::Splitter);
    window.send(vec![key(Key::ArrowDown)]);
    let (taller, _) = splitter(&mut window);
    // The strip is as tall as what it holds, less than its old 200, and
    // the splitter changes it by 24 from there.
    let pixels = |said: Option<String>| -> u32 {
        let said = said.unwrap_or_default();
        let number = said.trim_end_matches(" pixels").parse();
        number.unwrap_or_else(|_| panic!("{said:?}"))
    };
    let fit = pixels(before);
    assert!(fit < 200, "the strip keeps room it does not use: {fit}");
    assert_eq!(pixels(taller), fit + 24);
    window.send(vec![key(Key::ArrowUp)]);
    window.send(vec![key(Key::ArrowUp)]);
    let (shorter, _) = splitter(&mut window);
    assert_eq!(pixels(shorter), fit - 24);
}

/// The first row of the log in view.
fn first_row(window: &mut Window) -> Option<(u64, String)> {
    window.act(Vec::new()).into_iter().next()
}

#[test]
fn choosing_never_moves_the_log_and_go_to_does() {
    let mut window = events_window();
    let selected = |window: &mut Window| {
        let view = window.main.workbench_mut().view();
        view.and_then(|view| view.selection())
            .map(|selection| selection.start().get())
    };
    let before = first_row(&mut window);
    let was = selected(&mut window);
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    window.send(vec![key(Key::ArrowRight)]);
    window.send(vec![key_with(Key::ArrowRight, Modifiers::SHIFT)]);
    window.settle();
    assert_eq!(first_row(&mut window), before, "choosing moved the log");
    assert_eq!(selected(&mut window), was);
    // Buckets 2 and 3, from 09:00:05: the JSON event at :05 is its third.
    click(&mut window, "Go to");
    let started = Instant::now();
    let wanted = json_log(2).len() as u64;
    assert_ne!(was, Some(wanted));
    loop {
        window.settle();
        let at = selected(&mut window);
        if at == Some(wanted) {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(60), "{at:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn enter_in_the_chart_lists_the_events_of_the_chosen_buckets() {
    let mut window = events_window();
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    window.send(vec![key(Key::Enter)]);
    window.settle();
    let records = window.main.workbench().chart_records();
    assert!(records.is_some(), "Enter listed nothing");
    says(&mut window, "Chart records");
}

#[test]
fn range_counts_exact_times_and_says_why_it_cannot() {
    let mut window = events_window();
    expand(&mut window);
    click(&mut window, "Range…");
    click(&mut window, "From (UTC)");
    window.send(vec![eframe::egui::Event::Text(
        "2026-03-01 09:00".to_owned(),
    )]);
    click(&mut window, "Before (UTC)");
    window.send(vec![eframe::egui::Event::Text(
        "2026-03-01 09:01".to_owned(),
    )]);
    window.send(vec![key(Key::Enter)]);
    counted(&mut window);
    says(
        &mut window,
        "Whole time › 2026-03-01 09:00:00 to 09:01:00 UTC.",
    );
    says(&mut window, "60 events in ");
    let range = window.main.workbench().frequency_choice().range;
    // A time that cannot be read is refused, with the reason, and nothing is
    // counted again.
    let from = crate::timeline_support::place(&mut window, "2026-03-01 09:00:00");
    window.send(vec![eframe::egui::Event::PointerMoved(from)]);
    window.send(vec![crate::log_window::press(from, true)]);
    window.send(vec![crate::log_window::press(from, false)]);
    window.send(vec![eframe::egui::Event::Text("x".to_owned())]);
    window.send(vec![key(Key::Enter)]);
    window.settle();
    says(&mut window, "is not a time: write it as YYYY-MM-DD HH:MM");
    assert_eq!(window.main.workbench().frequency_choice().range, range);
}

/// `files` files, the chart shown, in the smallest window.
fn smallest(files: usize, expanded: bool) -> Window {
    let mut window = Window::with_config(crate::timeline_support::quick());
    for index in 0..files {
        let name = format!("file-{index:02}.log");
        let source = open(&mut window, &name, b"2026-03-01 09:00:00.000 INFO a\n");
        choose(&mut window, source, choice(BuiltinProfile::GenericText));
    }
    window.ctx.enable_accesskit();
    show_events(&mut window);
    if expanded {
        expand(&mut window);
    }
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    window.settle();
    window
}

fn header_and_log_in_view(window: &mut Window) {
    let output = window.settle();
    let tree = Tree::of(&output);
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    let log = log_bounds(&tree);
    assert!(
        log.height() >= sizes::LOG_TEXT && screen.contains_rect(log),
        "the log has {log:?}"
    );
    let drawn = crate::support::texts(&output);
    let events = drawn.iter().find(|(_, text)| text == "Events");
    assert!(
        events.is_some_and(|(place, _)| screen.contains_rect(*place)),
        "the header is not in view"
    );
}

fn tab_brings_each_control_into_view(window: &mut Window, expected: &[&str]) {
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    let mut reached = Vec::new();
    loop {
        let tree = Tree::of(&window.settle());
        let focus = tree.focus();
        if reached.contains(&focus) {
            break;
        }
        let Some(bounds) = tree.focus_bounds() else {
            panic!("{focus:?} is nowhere");
        };
        let seen = screen.y_range().contains(bounds.min.y)
            && screen.y_range().contains(bounds.max.y)
            && screen.x_range().contains(bounds.min.x);
        assert!(seen, "{focus:?} at {bounds:?}");
        reached.push(focus);
        window.send(vec![key(Key::Tab)]);
    }
    let names: Vec<_> = reached.iter().map(|(_, name)| name.as_str()).collect();
    for control in expected {
        assert!(names.contains(control), "{control} is not in {names:?}");
    }
}

#[test]
fn in_the_smallest_window_the_strip_keeps_its_header_and_the_log_a_row() {
    header_and_log_in_view(&mut smallest(37, false));
    // The row of 37 tabs scrolls by itself; two keep every control in view.
    let mut window = smallest(2, false);
    header_and_log_in_view(&mut window);
    tab_brings_each_control_into_view(
        &mut window,
        &[
            "Expand the Events chart",
            "Hide the Events chart",
            "Height of the Events chart: Up and Down change it",
        ],
    );
}

#[test]
fn in_the_smallest_window_the_expanded_chart_keeps_its_header_and_the_log_a_row() {
    header_and_log_in_view(&mut smallest(37, true));
    let mut window = smallest(2, true);
    header_and_log_in_view(&mut window);
    tab_brings_each_control_into_view(
        &mut window,
        &[
            "Shrink the Events chart to a strip",
            "Count with these options",
            "Range…",
        ],
    );
}
