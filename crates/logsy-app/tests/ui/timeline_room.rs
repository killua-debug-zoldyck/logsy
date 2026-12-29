//! The timeline and the dialog with many sources and in a small window: the
//! list keeps its room and every control can be reached and seen.

use eframe::egui::{Event, FullOutput, Key, Modifiers, Shape, vec2};
use logsy_app::{ReadingChoice, WorkbenchConfig};
use logsy_parser::BuiltinProfile;

use crate::log_window::{Window, key, key_with};
use crate::timeline_support::{
    built, choice, choose, click, says, show_filters, show_timeline, text_log, timeline_rows,
};

const SOURCES: usize = 37;

/// `SOURCES` open logs, the first `chosen` of them with a profile.
fn many(chosen: usize) -> Window {
    let mut window = Window::with_config(WorkbenchConfig::default());
    let paths: Vec<_> = (0..SOURCES)
        .map(|n| window.log(&format!("s{n:02}.log"), &text_log(30)))
        .collect();
    window.main.open(&paths);
    window.settle();
    let session = window.main.workbench().session();
    let sources: Vec<_> = session.sources().iter().map(|one| one.id()).collect();
    for source in sources.into_iter().take(chosen) {
        choose(&mut window, source, choice(BuiltinProfile::GenericText));
    }
    window
}

fn small(window: &mut Window) {
    window.size = vec2(480.0, 320.0);
    window.settle();
}

/// The texts that can be seen: not those cut away by a scrolled area or
/// outside the window.
pub fn seen(window: &Window, output: &FullOutput) -> Vec<String> {
    let screen = eframe::egui::Rect::from_min_size(Default::default(), window.size);
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => {
                let middle = text.pos + text.galley.size() / 2.0;
                let is_seen = clipped.clip_rect.contains(middle) && screen.contains(middle);
                is_seen.then(|| text.galley.text().to_owned())
            }
            _ => None,
        })
        .collect()
}

/// Whether the line around the control with the keyboard can be seen.
pub fn focus_is_seen(window: &Window, output: &FullOutput) -> bool {
    let screen = eframe::egui::Rect::from_min_size(Default::default(), window.size);
    output.shapes.iter().any(|clipped| match &clipped.shape {
        Shape::Rect(shape) if shape.stroke.width == 2.0 => {
            let middle = shape.rect.center();
            clipped.clip_rect.contains(middle) && screen.contains(middle)
        }
        _ => false,
    })
}

/// The name of what has the keyboard.
pub fn focused(output: &FullOutput) -> String {
    let Some(tree) = &output.platform_output.accesskit_update else {
        panic!("there is no tree");
    };
    let node = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
    let name = node.and_then(|(_, node)| node.label().or_else(|| node.value()));
    name.unwrap_or_default().to_owned()
}

/// Presses Tab until the control whose name ends in `name` has the keyboard,
/// and checks on the way that what has it can be seen if `seen_of` says so.
fn tab_to(window: &mut Window, name: &str, seen_of: impl Fn(&str) -> bool) {
    walk_to(window, key(Key::Tab), name, seen_of);
}

/// `tab_to` with the key that is pressed.
pub fn walk_to(window: &mut Window, press: Event, name: &str, seen_of: impl Fn(&str) -> bool) {
    let mut passed = Vec::new();
    for _ in 0..400 {
        window.send(vec![press.clone()]);
        let output = window.settle();
        let focus = focused(&output);
        if seen_of(&focus) {
            assert!(focus_is_seen(window, &output), "{focus:?} is out of view");
        }
        if focus == name {
            return;
        }
        passed.push(focus);
    }
    panic!("{name:?} is not reached: {passed:?}");
}

fn assert_filters_are_seen(window: &Window, output: &FullOutput) {
    let shown = seen(window, output);
    for name in ["Change…", "Apply filters"] {
        assert!(shown.iter().any(|text| text == name), "{name}: {shown:?}");
    }
}

#[test]
fn many_sources_without_a_profile_are_summed_up_and_the_list_stays() {
    let mut window = many(1);
    let output = show_timeline(&mut window);
    assert!(
        timeline_rows(&output).len() >= 15,
        "{:?}",
        seen(&window, &output)
    );
    says(&mut window, "36 sources are not read: no profile chosen.");
    assert!(!window.text().contains("s05.log is not in the timeline"));
    click(&mut window, "Show them");
    says(&mut window, "s01.log is not in the timeline");
    let output = window.settle();
    assert!(timeline_rows(&output).len() >= 10);
    // Nor do the notes push the filters away.
    assert_filters_are_seen(&window, &output);
    click(&mut window, "Hide them");
    assert!(!window.text().contains("s01.log is not in the timeline"));
}

#[test]
fn many_sources_in_the_filters_leave_the_list_its_room() {
    let mut window = many(SOURCES);
    // Narrow, so that the boxes of the sources take many rows.
    window.size = vec2(480.0, 700.0);
    show_timeline(&mut window);
    show_filters(&mut window);
    let output = window.settle();
    assert!(
        timeline_rows(&output).len() >= 15,
        "{:?}",
        seen(&window, &output)
    );
    // The sources do not push the rest of the filters away.
    let shown = seen(&window, &output);
    assert!(shown.iter().any(|text| text == "trace"), "{shown:?}");
}

#[test]
fn a_small_window_keeps_some_rows_and_the_buttons() {
    for chosen in [1, SOURCES] {
        let mut window = many(chosen);
        show_timeline(&mut window);
        small(&mut window);
        let output = window.settle();
        let shown = seen(&window, &output);
        let rows = shown.iter().filter(|text| text.starts_with("2026-03-01T"));
        assert!(rows.count() >= 3, "{chosen}: {shown:?}");
        assert!(shown.iter().any(|text| text == "Build again"), "{shown:?}");
    }
}

#[test]
fn the_keyboard_brings_a_note_and_a_filter_into_view() {
    let mut window = many(1);
    show_timeline(&mut window);
    window.ctx.enable_accesskit();
    click(&mut window, "Show them");
    let last = "s36.log is not in the timeline: no profile is chosen for it.";
    tab_to(&mut window, last, |name| {
        name.contains("is not in the timeline")
    });
    tab_to(&mut window, "Apply filters", |name| name == "Apply filters");
}

#[test]
fn the_keyboard_brings_a_source_of_the_filters_into_view() {
    let mut window = many(SOURCES);
    show_timeline(&mut window);
    show_filters(&mut window);
    window.ctx.enable_accesskit();
    window.settle();
    // Past the tabs, which have the same names.
    tab_to(&mut window, "How sources are read", |_| false);
    tab_to(&mut window, "s30.log", |name| name.ends_with(".log"));
    small(&mut window);
    // The levels come after the sources.
    tab_to(&mut window, "trace", |name| {
        name == "trace" || name == "s36.log"
    });
}

#[test]
fn in_a_small_window_every_control_of_the_dialog_is_reached_and_seen() {
    let mut window = many(0);
    small(&mut window);
    window.send(vec![key_with(Key::T, Modifiers::CTRL)]);
    let output = window.settle();
    let shown = seen(&window, &output);
    for name in ["How sources are read", "Apply", "Cancel"] {
        assert!(shown.iter().any(|text| text == name), "{name}: {shown:?}");
    }
    window.ctx.enable_accesskit();
    window.settle();
    let of_a_source = |name: &str| name.contains("s36.log") || name.contains("s10.log");
    tab_to(&mut window, "Open the setup of s36.log", of_a_source);
    tab_to(&mut window, "Apply", |name| name.contains("s36.log"));
    window.act(vec![key(Key::Enter)]);
    assert!(!window.text().contains("Nothing is chosen for you"));
}

#[test]
fn going_backwards_in_a_small_window_brings_the_filters_and_the_notes_into_view() {
    let mut window = many(20);
    show_timeline(&mut window);
    show_filters(&mut window);
    small(&mut window);
    window.ctx.enable_accesskit();
    window.settle();
    // From the list, so the last controls above it come first.
    let back = key_with(Key::Tab, Modifiers::SHIFT);
    walk_to(&mut window, back.clone(), "s19.log", |name| {
        name == "s19.log"
    });
    walk_to(&mut window, back, "Show them", |name| {
        name == "Show them" || name.ends_with(".log")
    });
}

#[test]
fn an_opened_group_stays_the_one_that_was_opened() {
    let mut window = many(0);
    window.send(vec![key_with(Key::T, Modifiers::CTRL)]);
    window.settle();
    click(&mut window, "Cancel");
    let session = window.main.workbench().session();
    let sources: Vec<_> = session.sources().iter().map(|one| one.id()).collect();
    let bad_zone = ReadingChoice {
        time_zone: Some("Nowhere/Town".to_owned()),
        ..choice(BuiltinProfile::GenericText)
    };
    for source in &sources[..4] {
        choose(&mut window, *source, bad_zone.clone());
    }
    window.main.workbench_mut().build_timeline_now();
    built(&mut window);
    // The first of the two groups: those with the zone.
    click(&mut window, "Show them");
    says(&mut window, "s00.log is not in the timeline: its time zone");
    // The other group comes first now.
    for source in &sources[..4] {
        choose(&mut window, *source, ReadingChoice::default());
    }
    for source in &sources[4..8] {
        choose(&mut window, *source, bad_zone.clone());
    }
    window.main.workbench_mut().build_timeline_now();
    built(&mut window);
    says(&mut window, "s04.log is not in the timeline: its time zone");
    assert!(
        !window
            .text()
            .contains("s00.log is not in the timeline: no profile")
    );
}
