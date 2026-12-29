//! One moment of the timeline shown in the other logs, on screen.

use std::time::Duration;

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, ViewportEvent, ViewportId, vec2};
use logsy_app::{TabContent, TimelineFilterChange, WorkbenchConfig};
use logsy_parser::{BuiltinProfile, Severity, SeverityFilter};

use crate::accessible::{name, spoken, tree};
use crate::log_window::{Window, key, key_with};
use crate::support::{all_text, frame, input, texts};
use crate::timeline_room::{focus_is_seen, focused, seen, walk_to};
use crate::timeline_support::{
    built, choice, choose, click, open, says, show_timeline, text_log, two_logs,
};

const BUTTON: &str = "Show this moment in other sources";

fn ctrl_m() -> Event {
    key_with(Key::M, Modifiers::CTRL)
}

/// `a.log`, `b.log` and `c.log`, of which the last has no timed event, with
/// their timeline and its first row of a.log marked. The line of c.log without
/// a time comes before it.
fn marked() -> Window {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 500);
    let c = open(&mut window, "c.log", b"no time here\nnor here\n");
    choose(&mut window, c, choice(BuiltinProfile::GenericText));
    show_timeline(&mut window);
    window.act(vec![key(Key::ArrowDown)]);
    window.act(vec![key(Key::ArrowDown)]);
    window
}

fn active_label(window: &Window) -> String {
    let session = window.main.workbench().session();
    let tab = session.active().and_then(|tab| session.tab(tab));
    match tab.map(|tab| tab.content()) {
        Some(TabContent::Source(one)) => session
            .source(one.source())
            .map_or_else(String::new, |source| source.label().to_owned()),
        Some(TabContent::Timeline(_)) => "Timeline".to_owned(),
        Some(TabContent::Metrics(_)) => "Metrics".to_owned(),
        None => String::new(),
    }
}

#[test]
fn ctrl_m_moves_the_other_logs_and_lists_what_each_answers() {
    let mut window = marked();
    window.act(vec![ctrl_m()]);
    says(&mut window, "At 2026-03-01T09:00:00Z in the other logs.");
    says(&mut window, "moved, 1 s later");
    says(&mut window, "not moved: it has no event with a time");
    assert_eq!(active_label(&window), "Timeline");
    let text = window.text();
    assert!(!text.contains("Filters are on"), "{text}");
}

#[test]
fn the_button_does_the_same_and_says_why_it_cannot_without_a_mark() {
    let (window, ..) = two_logs(WorkbenchConfig::default(), 20);
    let mut window = window;
    show_timeline(&mut window);
    says(&mut window, "No event is marked.");
    click(&mut window, BUTTON);
    assert!(
        window
            .main
            .workbench()
            .timeline()
            .is_some_and(|one| one.moment().is_none())
    );
    window.act(vec![key(Key::ArrowDown)]);
    let text = window.text();
    assert!(!text.contains("No event is marked."), "{text}");
    click(&mut window, BUTTON);
    says(&mut window, "moved, 1 s later");
}

#[test]
fn ctrl_m_without_a_mark_says_what_to_do_and_elsewhere_does_nothing() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 20);
    window.act(vec![ctrl_m()]);
    let text = window.text();
    assert!(!text.contains("Mark an event"), "{text}");
    show_timeline(&mut window);
    window.act(vec![ctrl_m()]);
    says(&mut window, "Mark an event of the timeline first.");
}

#[test]
fn ctrl_m_does_nothing_behind_the_dialog() {
    let mut window = marked();
    click(&mut window, "How sources are read");
    window.act(vec![ctrl_m()]);
    assert!(
        window
            .main
            .workbench()
            .timeline()
            .is_some_and(|one| one.moment().is_none())
    );
}

#[test]
fn ctrl_m_in_a_filter_field_is_not_an_enter_and_types_nothing() {
    let mut window = marked();
    crate::timeline_support::show_filters(&mut window);
    click(&mut window, "From (UTC)");
    window.send(vec![Event::Text("yesterday".to_owned())]);
    window.act(vec![ctrl_m()]);
    built(&mut window);
    let text = window.text();
    assert!(text.contains("moved, 1 s later"), "{text}");
    // Enter would have applied the field, which cannot be read.
    assert!(!text.contains("is not a time"), "{text}");
    assert!(
        text.contains("yesterday") && !text.contains("yesterdaym"),
        "{text}"
    );
    window.act(vec![key(Key::Enter)]);
    built(&mut window);
    assert!(window.main.workbench().timeline().is_some());
}

#[test]
fn enter_or_a_click_on_an_answer_shows_that_log_at_the_line() {
    let mut window = marked();
    window.act(vec![ctrl_m()]);
    // The list has the keyboard.
    window.act(vec![key(Key::ArrowDown)]);
    window.act(vec![key(Key::Enter)]);
    assert_eq!(active_label(&window), "b.log");
    let view = window.main.workbench_mut().view();
    assert!(
        view.is_some_and(|view| !view.follow.is_following() && view.rows.top().line == Some(1))
    );
    // The answers stay, and the other one can be clicked.
    click(&mut window, "not moved: it has no event with a time");
    assert_eq!(active_label(&window), "c.log");
    says(&mut window, "c.log: not moved: it has no event with a time");
}

#[test]
fn a_click_on_the_name_of_an_answer_picks_it() {
    let mut window = marked();
    window.act(vec![ctrl_m()]);
    click(&mut window, "moved, 1 s later");
    assert_eq!(active_label(&window), "b.log");
}

#[test]
fn escape_closes_the_answers_and_the_timeline_has_the_keyboard_again() {
    let mut window = marked();
    window.act(vec![ctrl_m()]);
    window.act(vec![key(Key::Escape)]);
    let text = window.text();
    assert!(!text.contains("in the other logs"), "{text}");
    window.act(vec![key(Key::ArrowDown)]);
    window.act(vec![key(Key::Enter)]);
    assert_eq!(active_label(&window), "b.log");
}

#[test]
fn under_filters_the_answers_say_that_only_shown_events_count() {
    let mut window = marked();
    let filter = TimelineFilterChange {
        severity: Some(SeverityFilter::of(&[Severity::Info])),
        ..TimelineFilterChange::default()
    };
    window.main.workbench_mut().set_timeline_filter(filter);
    built(&mut window);
    window.act(vec![key(Key::ArrowDown)]);
    window.act(vec![ctrl_m()]);
    says(
        &mut window,
        "Filters are on: only the events that the timeline shows count.",
    );
    says(
        &mut window,
        "moved, 1 s later; the nearest among the events shown",
    );
}

#[test]
fn a_new_build_takes_the_answers_away() {
    let mut window = marked();
    window.act(vec![ctrl_m()]);
    window.main.workbench_mut().build_timeline_now();
    built(&mut window);
    let text = window.text();
    assert!(!text.contains("in the other logs"), "{text}");
}

#[test]
fn the_answers_are_a_list_with_names_and_the_button_has_one() {
    let mut window = spoken(marked());
    window.act(vec![ctrl_m()]);
    let tree_now = tree(&mut window);
    assert_eq!(tree_now.focus(), (Role::ListBox, "Same moment".to_owned()));
    let items: Vec<_> = tree_now
        .all(Role::ListBoxOption)
        .into_iter()
        .map(name)
        .collect();
    assert!(
        items.contains(&"b.log: moved, 1 s later".to_owned()),
        "{items:?}"
    );
    assert!(
        tree_now
            .all(Role::Button)
            .iter()
            .any(|one| name(one) == BUTTON)
    );
}

#[test]
fn a_disabled_button_says_why_to_a_screen_reader() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 20);
    show_timeline(&mut window);
    let mut window = spoken(window);
    let tree_now = tree(&mut window);
    let buttons: Vec<_> = tree_now.all(Role::Button).into_iter().map(name).collect();
    let expected = format!("{BUTTON}. No event is marked.");
    assert!(buttons.contains(&expected), "{buttons:?}");
}

#[test]
fn a_hostile_name_is_drawn_safely() {
    let mut window = Window::new();
    let a = open(&mut window, "a.log", &text_log(5));
    let b = open(&mut window, "b\u{202e}.log", &text_log(5));
    choose(&mut window, a, choice(BuiltinProfile::GenericText));
    choose(&mut window, b, choice(BuiltinProfile::GenericText));
    show_timeline(&mut window);
    window.act(vec![key(Key::ArrowDown)]);
    let output = window.send(vec![ctrl_m()]);
    drop(output);
    let text = all_text(&window.settle());
    assert!(text.contains("moved, at the same time"), "{text}");
    assert!(!text.contains('\u{202e}'), "{text}");
}

#[test]
fn many_logs_in_a_small_window_keep_an_answer_in_view() {
    let mut window = Window::new();
    let paths: Vec<_> = (0..37)
        .map(|n| window.log(&format!("s{n:02}.log"), &text_log(30)))
        .collect();
    window.main.open(&paths);
    window.settle();
    let sources: Vec<_> = window
        .main
        .workbench()
        .session()
        .sources()
        .iter()
        .map(|one| one.id())
        .collect();
    for source in sources {
        choose(&mut window, source, choice(BuiltinProfile::GenericText));
    }
    show_timeline(&mut window);
    window.act(vec![key(Key::ArrowDown)]);
    window.size = vec2(480.0, 320.0);
    window.settle();
    let mut window = spoken(window);
    window.act(vec![ctrl_m()]);
    let output = window.settle();
    let visible = seen(&window, &output);
    let mut drawn = texts(&output).into_iter();
    let answer = drawn.find(|(_, text)| text.starts_with("moved"));
    // The name leaves the answer most of the row.
    assert!(answer.is_some_and(|(place, _)| place.min.x < 220.0));
    assert!(
        visible.iter().any(|one| one.starts_with("moved")),
        "{visible:?}"
    );
    assert_eq!(focused(&output), "Same moment");
    assert!(focus_is_seen(&window, &output));
    // The last one is reached by keys.
    window.act(vec![key(Key::End)]);
    let output = window.settle();
    let visible = seen(&window, &output);
    assert!(
        visible.iter().any(|one| one == "s36.log"),
        "last: {visible:?}"
    );
    walk_to(&mut window, key(Key::Tab), "File", |_| false);
}

#[test]
fn enter_on_the_button_shows_the_answers_and_picks_none_of_them() {
    let mut window = spoken(marked());
    walk_to(&mut window, key(Key::Tab), BUTTON, |_| true);
    window.act(vec![key(Key::Enter)]);
    assert_eq!(active_label(&window), "Timeline");
    assert_eq!(focused(&window.settle()), "Same moment");
}

#[test]
fn in_a_small_window_the_keyboard_reaches_and_shows_the_button() {
    let mut window = marked();
    window.size = vec2(480.0, 320.0);
    window.settle();
    let mut window = spoken(window);
    walk_to(&mut window, key(Key::Tab), BUTTON, |name| name == BUTTON);
    // And back to it from below, where it was scrolled away.
    walk_to(&mut window, key(Key::Tab), "Apply filters", |_| false);
    let back = key_with(Key::Tab, Modifiers::SHIFT);
    walk_to(&mut window, back, BUTTON, |name| name == BUTTON);
}

#[test]
fn answers_on_screen_draw_no_frames() {
    let mut window = marked();
    window.act(vec![ctrl_m()]);
    let output = window.settle();
    let viewport = &output.viewport_output[&ViewportId::ROOT];
    assert!(viewport.repaint_delay > Duration::from_secs(3_600));
}

fn has_no_moment(window: &Window) -> bool {
    let timeline = window.main.workbench().timeline();
    timeline.is_some_and(|one| one.moment().is_none())
}

#[test]
fn ctrl_m_behind_the_folder_dialog_moves_nothing_and_takes_no_keyboard() {
    let mut window = marked();
    window.act(vec![key_with(Key::O, Modifiers::CTRL | Modifiers::SHIFT)]);
    window.act(vec![ctrl_m()]);
    assert!(has_no_moment(&window));
    window.act(vec![Event::Text("typed".to_owned())]);
    says(&mut window, "typed");
}

#[test]
fn ctrl_m_behind_the_question_on_closing_moves_nothing() {
    let mut window =
        Window::showing(b"2026-03-01 09:00:00.000 INFO a\n2026-03-01 09:00:01.000 INFO b\n");
    let source = window.main.workbench().session().sources()[0].id();
    // A note that is not saved makes closing ask.
    for k in [Key::ArrowDown, Key::F2, Key::B] {
        window.act(vec![key_with(k, Modifiers::CTRL)]);
    }
    window.act(vec![key(Key::Home)]);
    click(&mut window, "Edit note");
    window.act(vec![Event::Text("a note".to_owned())]);
    click(&mut window, "Apply note");
    window.act(vec![key_with(Key::B, Modifiers::CTRL)]);
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    show_timeline(&mut window);
    window.act(vec![key(Key::ArrowDown)]);
    let mut input = input(vec![]);
    let viewport = input.viewports.entry(input.viewport_id).or_default();
    viewport.events.push(ViewportEvent::Close);
    frame(&window.ctx, input, |ui| window.main.draw(ui));
    says(&mut window, "Keep editing");
    window.act(vec![ctrl_m()]);
    assert!(has_no_moment(&window));
}

#[test]
fn ctrl_m_while_the_timeline_is_built_says_why_nothing_moves() {
    let mut window = marked();
    window.main.workbench_mut().build_timeline_now();
    let output = window.send(vec![ctrl_m()]);
    let output_after = window.send(Vec::new());
    let text = all_text(&output) + &all_text(&output_after);
    assert!(text.contains("The timeline is being built."), "{text}");
}

#[test]
fn a_new_moment_has_no_answer_marked() {
    let mut window = marked();
    window.act(vec![ctrl_m()]);
    window.act(vec![key(Key::ArrowDown)]);
    window.act(vec![key(Key::ArrowDown)]);
    let marked_answer = "c.log: not moved: it has no event with a time";
    says(&mut window, marked_answer);
    window.act(vec![ctrl_m()]);
    let text = window.text();
    assert!(!text.contains(marked_answer), "{text}");
}

#[test]
fn with_one_log_the_answers_say_that_there_is_no_other() {
    let mut window = Window::showing(b"2026-03-01 09:00:00.000 INFO a\n");
    let source = window.main.workbench().session().sources()[0].id();
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    show_timeline(&mut window);
    window.act(vec![key(Key::ArrowDown)]);
    window.act(vec![ctrl_m()]);
    says(&mut window, "There is no other log.");
}

#[test]
fn the_marked_event_stays_in_view_when_the_answers_open() {
    for size in [vec2(1200.0, 760.0), vec2(480.0, 320.0)] {
        let mut window = marked();
        window.size = size;
        window.act(vec![key(Key::End)]);
        let mut window = spoken(window);
        let marked_in_view = |window: &mut Window| {
            let tree = tree(window);
            let options = tree.all(Role::ListBoxOption);
            options.iter().any(|one| one.is_selected() == Some(true))
        };
        assert!(marked_in_view(&mut window), "before, at {size:?}");
        window.act(vec![ctrl_m()]);
        assert!(!has_no_moment(&window), "at {size:?}");
        assert!(marked_in_view(&mut window), "after, at {size:?}");
    }
}
