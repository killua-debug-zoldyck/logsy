//! The search bar docked between the log and the results panel (UI redesign
//! phase 4): where it is, what has the keyboard, its switches and its keys.

use eframe::egui::accesskit::{Node, Role, Toggled};
use eframe::egui::{Event, Key, Modifiers, Pos2, Rect, pos2, vec2};
use logsy_app::ui::sizes;

use crate::accessible::{Tree, name, spoken, tree};
use crate::log_window::{Window, key, key_with, lines, rows};
use crate::search::{enter, search};
use crate::support::texts;
use crate::tabs::click_on;

const CTRL: Modifiers = Modifiers::CTRL;

const FIELD: (Role, &str) = (Role::TextInput, "Text to search for");

fn bounds(node: &Node) -> Rect {
    let Some(bounds) = node.bounds() else {
        panic!("{} is not drawn", name(node));
    };
    Rect::from_min_max(
        pos2(bounds.x0 as f32, bounds.y0 as f32),
        pos2(bounds.x1 as f32, bounds.y1 as f32),
    )
}

/// The node of `role` named `wanted`.
fn named<'a>(tree: &'a Tree, role: Role, wanted: &str) -> &'a Node {
    let all = tree.all(role);
    let found = all.iter().find(|node| name(node) == wanted);
    match found {
        Some(node) => node,
        None => panic!(
            "no {role:?} {wanted:?} in {:?}",
            all.iter().map(|n| name(n))
        ),
    }
}

fn field(tree: &Tree) -> &Node {
    named(tree, FIELD.0, FIELD.1)
}

/// The text in the search field.
fn field_text(window: &mut Window) -> String {
    let tree = tree(window);
    field(&tree).value().unwrap_or_default().to_owned()
}

fn has_focus(window: &mut Window, role: Role, wanted: &str) -> bool {
    tree(window).focus() == (role, wanted.to_owned())
}

#[test]
fn the_bar_is_between_the_log_and_the_results_panel_without_ctrl_f() {
    let mut window = spoken(Window::showing(&lines(500)));
    let tree = tree(&mut window);
    let log = bounds(named(&tree, Role::ListBox, "Log app.log"));
    let field = bounds(field(&tree));
    let matches = bounds(named(&tree, Role::Tab, "Matches"));
    assert!(log.max.y <= field.min.y + 0.5, "{log:?} {field:?}");
    assert!(field.max.y <= matches.min.y + 0.5, "{field:?} {matches:?}");
}

#[test]
fn ctrl_f_gives_the_field_the_keyboard_and_moves_nothing() {
    let mut window = spoken(Window::showing(&lines(500)));
    let before = rows(&window.settle());
    let place = bounds(field(&tree(&mut window)));
    let shown = window.act(vec![key_with(Key::F, CTRL)]);
    assert!(has_focus(&mut window, FIELD.0, FIELD.1));
    assert_eq!(shown, before, "the log stays");
    assert_eq!(bounds(field(&tree(&mut window))), place, "the bar stays");
    // From a list as well.
    window.act(vec![key_with(Key::B, CTRL)]);
    assert!(has_focus(&mut window, Role::ListBox, "Bookmarks"));
    window.act(vec![key_with(Key::F, CTRL)]);
    assert!(has_focus(&mut window, FIELD.0, FIELD.1));
}

#[test]
fn ctrl_f_selects_the_text_so_that_typing_replaces_it() {
    let mut window = spoken(Window::showing(&lines(500)));
    search(&mut window, "line 4");
    window.act(vec![key(Key::Escape)]);
    assert!(!has_focus(&mut window, FIELD.0, FIELD.1));
    assert_eq!(field_text(&mut window), "line 4", "the text stays");
    window.act(vec![key_with(Key::F, CTRL)]);
    window.act(vec![Event::Text("x".to_owned())]);
    assert_eq!(field_text(&mut window), "x");
}

#[test]
fn ctrl_f_behind_a_dialog_does_nothing() {
    let mut window = spoken(Window::showing(&lines(500)));
    window.act(vec![key_with(Key::G, CTRL)]);
    let in_dialog = tree(&mut window).focus();
    window.act(vec![key_with(Key::F, CTRL)]);
    assert_eq!(tree(&mut window).focus(), in_dialog, "the dialog keeps it");
    window.act(vec![Event::Text("12".to_owned())]);
    assert_eq!(field_text(&mut window), "", "nothing is typed behind it");
}

#[test]
fn the_field_takes_no_text_from_a_selection() {
    let mut window = spoken(Window::showing(&lines(50)));
    window.act(vec![key_with(Key::A, CTRL)]);
    let selection = window
        .main
        .workbench_mut()
        .view()
        .and_then(|v| v.selection());
    assert!(selection.is_some_and(|one| !one.is_empty()));
    window.act(vec![key_with(Key::F, CTRL)]);
    assert_eq!(field_text(&mut window), "");
}

#[test]
fn the_switches_are_compact_named_and_show_that_they_are_on() {
    let mut window = spoken(Window::showing(b"Hit hit\n"));
    let drawn = |window: &mut Window| {
        let drawn = texts(&window.settle());
        drawn.into_iter().map(|(_, text)| text).collect::<Vec<_>>()
    };
    for compact in ["Aa", "ab|", ".*"] {
        assert!(
            drawn(&mut window).contains(&compact.to_owned()),
            "{compact}"
        );
    }
    let toggled = |window: &mut Window, wanted: &str| {
        let tree = tree(window);
        named(&tree, Role::Button, wanted).toggled()
    };
    // Letter case matters until it is switched off.
    assert_eq!(toggled(&mut window, "Match case"), Some(Toggled::True));
    click_on(&mut window, "Aa", 0);
    assert_eq!(toggled(&mut window, "Match case"), Some(Toggled::False));
    // Its tooltip says what it is.
    let aa = texts(&window.settle());
    let aa = aa
        .iter()
        .find(|(_, text)| text == "Aa")
        .map(|(rect, _)| *rect);
    let Some(aa) = aa else {
        panic!("Aa is not drawn");
    };
    window
        .ctx
        .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    window.send(vec![Event::PointerMoved(aa.center())]);
    assert!(drawn(&mut window).contains(&"Match case".to_owned()));
    // Whole word is off for a regular expression, with its reason.
    click_on(&mut window, ".*", 0);
    let tree = tree(&mut window);
    assert!(named(&tree, Role::Button, "Whole word").is_disabled());
    assert_eq!(
        named(&tree, Role::Button, "Regex").toggled(),
        Some(Toggled::True)
    );
}

#[test]
fn the_cross_in_the_field_clears_its_text() {
    let mut window = spoken(Window::showing(&lines(50)));
    let clears = |window: &mut Window| {
        let tree = tree(window);
        let buttons = tree.all(Role::Button);
        buttons
            .iter()
            .any(|node| name(node) == "Clear the search text")
    };
    assert!(!clears(&mut window), "nothing to clear");
    enter(&mut window, "line 4");
    assert!(clears(&mut window));
    crate::tabs::click_named(&mut window, "Clear the search text");
    assert_eq!(field_text(&mut window), "");
    assert!(!clears(&mut window));
}

#[test]
fn the_bar_has_no_close_button_and_stays_after_escape() {
    let mut window = spoken(Window::showing(&lines(500)));
    search(&mut window, "line 4");
    window.act(vec![key(Key::Escape)]);
    assert!(window.main.workbench().active_search().is_none());
    let tree = tree(&mut window);
    field(&tree);
    let buttons = tree.all(Role::Button);
    assert!(buttons.iter().all(|node| name(node) != "Close"));
}

#[test]
fn escape_in_the_results_list_ends_the_search() {
    let mut window = spoken(Window::showing(&lines(500)));
    search(&mut window, "line 4");
    window.act(vec![key(Key::ArrowDown)]);
    assert!(has_focus(&mut window, Role::ListBox, "Matches"));
    window.act(vec![key(Key::Escape)]);
    assert!(window.main.workbench().active_search().is_none());
    let shown = window.act(vec![key(Key::End)]);
    assert_eq!(shown.last().map(|row| row.0), Some(500), "the log has it");
}

#[test]
fn down_in_the_field_moves_the_keyboard_into_the_results() {
    let mut window = spoken(Window::showing(&lines(500)));
    search(&mut window, "line 4");
    assert!(has_focus(&mut window, FIELD.0, FIELD.1));
    window.act(vec![key(Key::ArrowDown)]);
    assert!(has_focus(&mut window, Role::ListBox, "Matches"));
    // The key moved the keyboard, not the mark.
    let current = window.main.workbench().active_search();
    assert_eq!(
        current.and_then(|s| s.current()).map(|m| m.line_number),
        Some(4)
    );
    window.act(vec![key(Key::ArrowDown), key(Key::Enter)]);
    let current = window.main.workbench().active_search();
    assert_eq!(
        current.and_then(|s| s.current()).map(|m| m.line_number),
        Some(40)
    );
}

#[test]
fn the_count_is_beside_the_field_and_notes_are_under_it() {
    let line = format!("{}hit\n", "x".repeat(50_000));
    let mut window = spoken(Window::showing(line.as_bytes()));
    search(&mut window, "hit");
    let output = window.settle();
    let tree = Tree::of(&output);
    let field = bounds(field(&tree));
    let matches = bounds(named(&tree, Role::Tab, "Matches"));
    let drawn = texts(&output);
    let place = |wanted: &str| {
        let found = drawn.iter().find(|(_, text)| text.contains(wanted));
        match found {
            Some((rect, _)) => *rect,
            None => panic!("{wanted} is not drawn"),
        }
    };
    let count = place("1 match");
    assert!(field.y_range().contains(count.center().y), "{count:?}");
    assert!(count.min.x > field.max.x);
    let note = place("not shown, at byte offset");
    assert!(note.min.y >= field.max.y && note.max.y <= matches.min.y);
}

/// Whether the control named `wanted` and the status bar are on screen.
fn assert_in_smallest_window(window: &mut Window, role: Role, wanted: &str) {
    let output = window.settle();
    let tree = Tree::of(&output);
    assert_eq!(tree.focus(), (role, wanted.to_owned()));
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    let Some(focus) = tree.focus_bounds() else {
        panic!("{wanted} has the keyboard and is not drawn");
    };
    let seen = screen.y_range().contains(focus.min.y)
        && screen.y_range().contains(focus.max.y)
        && screen.x_range().contains(focus.min.x);
    assert!(seen, "{wanted} at {focus:?}");
    let status = texts(&output);
    let status = status.iter().find(|(_, text)| text == "read-only");
    assert!(status.is_some_and(|(rect, _)| screen.contains_rect(*rect)));
}

#[test]
fn in_the_smallest_window_the_search_field_is_in_view() {
    let mut window = spoken(Window::showing(&lines(1_000)));
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    window.act(vec![key_with(Key::F, CTRL)]);
    assert_in_smallest_window(&mut window, FIELD.0, FIELD.1);
    // Also with results and notes.
    search(&mut window, "line 4");
    window.act(vec![key_with(Key::F, CTRL)]);
    assert_in_smallest_window(&mut window, FIELD.0, FIELD.1);
}

#[test]
fn in_the_smallest_window_each_results_tab_is_in_view() {
    let mut window = spoken(Window::showing(&lines(1_000)));
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    search(&mut window, "line 4");
    window.act(vec![key(Key::ArrowDown)]);
    assert_in_smallest_window(&mut window, Role::ListBox, "Matches");
    window.act(vec![key_with(Key::B, CTRL)]);
    assert_in_smallest_window(&mut window, Role::ListBox, "Bookmarks");
    window.act(vec![key_with(Key::R, CTRL)]);
    assert_in_smallest_window(&mut window, Role::ListBox, "Recent files");
    // Each tab of the panel, reached by Tab.
    for wanted in ["Matches", "Bookmarks", "Chart records", "Recent files"] {
        let mut pressed = 0;
        while !has_focus(&mut window, Role::Tab, wanted) {
            window.send(vec![key(Key::Tab)]);
            pressed += 1;
            assert!(pressed < 60, "Tab never reaches {wanted}");
        }
        assert_in_smallest_window(&mut window, Role::Tab, wanted);
    }
}

#[test]
fn f3_with_nothing_entered_gives_the_field_the_keyboard() {
    let mut window = spoken(Window::showing(&lines(50)));
    window.act(vec![key(Key::F3)]);
    assert!(has_focus(&mut window, FIELD.0, FIELD.1));
    assert!(window.main.workbench().active_search().is_none());
}
