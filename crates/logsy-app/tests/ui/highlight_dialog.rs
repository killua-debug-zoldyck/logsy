//! The dialog that edits the highlight rules.

use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, vec2};
use logsy_app::ui::sizes;
use logsy_workspace::HighlightStyle;

use crate::accessible::{name, spoken, tree};
use crate::log_window::{Window, key, key_with};
use crate::support::texts;
use crate::tabs::{click_named, click_on};

const LOG: &[u8] = b"12:00 [INFO] start\n12:00 [ERROR] db timeout here\n";

/// A window on `LOG` with the dialog open.
fn with_dialog() -> Window {
    let mut window = Window::showing(LOG);
    click_on(&mut window, "Highlights", 0);
    window
}

fn is_open(window: &mut Window) -> bool {
    window.text().contains("Highlight rules")
}

/// Draws until `done`.
fn wait_until(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let started = Instant::now();
    loop {
        window.send(Vec::new());
        if done(window) {
            window.settle();
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn styles_in_use(window: &Window) -> Vec<(String, HighlightStyle)> {
    let rules = window.main.workbench().highlight_rules();
    let rules = rules
        .map(|rules| rules.rules().to_vec())
        .unwrap_or_default();
    rules
        .into_iter()
        .map(|rule| {
            let text = match rule.pattern {
                logsy_workspace::PatternSpec::Literal(pattern) => pattern.text,
                logsy_workspace::PatternSpec::Regex(pattern) => pattern.pattern,
            };
            (text, rule.style)
        })
        .collect()
}

#[test]
fn the_dialog_opens_with_one_empty_rule_whose_pattern_has_the_keyboard() {
    let mut window = spoken(with_dialog());
    assert!(is_open(&mut window));
    window.act(vec![Event::Text("timeout".to_owned())]);
    assert!(window.text().contains("timeout"));
    let tree = tree(&mut window);
    let rules = tree.all(Role::Button).into_iter().map(name);
    let rules = rules.filter(|name| name.starts_with("Remove rule")).count();
    assert_eq!(rules, 1);
}

#[test]
fn applied_rules_are_in_use_and_the_dialog_closes() {
    let mut window = with_dialog();
    window.act(vec![Event::Text("timeout".to_owned())]);
    click_on(&mut window, "Apply", 0);
    wait_until(&mut window, "the rules", |window| {
        window.main.workbench().highlight_rules().is_some()
    });
    assert!(!is_open(&mut window));
    assert_eq!(
        styles_in_use(&window),
        [("timeout".to_owned(), HighlightStyle::Notice)]
    );
}

#[test]
fn enter_in_a_field_applies_the_rules() {
    let mut window = with_dialog();
    window.act(vec![Event::Text("db".to_owned())]);
    window.act(vec![key(Key::Enter)]);
    wait_until(&mut window, "the rules", |window| {
        window.main.workbench().highlight_rules().is_some()
    });
    assert_eq!(
        styles_in_use(&window),
        [("db".to_owned(), HighlightStyle::Notice)]
    );
}

#[test]
fn a_rule_that_cannot_be_used_is_named_and_the_dialog_stays() {
    let mut window = with_dialog();
    window.act(vec![Event::Text("(time".to_owned())]);
    click_named(&mut window, "Regex, rule 1");
    click_on(&mut window, "Apply", 0);
    wait_until(&mut window, "the reason", |window| {
        !window.main.workbench().highlights_are_applying()
    });
    let text = window.text();
    assert!(text.contains("Rule 1: "), "{text}");
    assert!(is_open(&mut window));
    assert!(window.main.workbench().highlight_rules().is_none());
}

#[test]
fn rules_are_added_moved_and_removed() {
    let mut window = with_dialog();
    window.act(vec![Event::Text("first".to_owned())]);
    click_on(&mut window, "Add rule", 0);
    window.act(vec![Event::Text("second".to_owned())]);
    // The second rule goes above the first.
    click_named(&mut window, "Move rule 2 up");
    click_on(&mut window, "Apply", 0);
    wait_until(&mut window, "the rules", |window| {
        window.main.workbench().highlight_rules().is_some()
    });
    let texts: Vec<String> = styles_in_use(&window)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert_eq!(texts, ["second", "first"]);
    // The dialog shows the rules in use.
    click_on(&mut window, "Highlights", 0);
    click_named(&mut window, "Remove rule 1");
    click_on(&mut window, "Apply", 0);
    wait_until(&mut window, "the rules", |window| {
        window
            .main
            .workbench()
            .highlight_rules()
            .is_some_and(|rules| rules.rules().len() == 1)
    });
    let texts: Vec<String> = styles_in_use(&window)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert_eq!(texts, ["first"]);
}

#[test]
fn the_style_is_chosen_from_a_list_that_says_each_sign() {
    let mut window = with_dialog();
    window.act(vec![Event::Text("db".to_owned())]);
    click_on(&mut window, "Notice, dotted underline", 0);
    click_on(&mut window, "Critical, double underline", 0);
    click_on(&mut window, "Apply", 0);
    wait_until(&mut window, "the rules", |window| {
        window.main.workbench().highlight_rules().is_some()
    });
    assert_eq!(
        styles_in_use(&window),
        [("db".to_owned(), HighlightStyle::Critical)]
    );
}

#[test]
fn turning_off_removes_the_rules_and_escape_changes_nothing() {
    let mut window = with_dialog();
    window.act(vec![Event::Text("db".to_owned())]);
    click_on(&mut window, "Apply", 0);
    wait_until(&mut window, "the rules", |window| {
        window.main.workbench().highlight_rules().is_some()
    });
    click_on(&mut window, "Highlights", 0);
    click_on(&mut window, "Add rule", 0);
    window.act(vec![key(Key::Escape)]);
    assert!(!is_open(&mut window));
    assert_eq!(styles_in_use(&window).len(), 1, "Escape applied the draft");
    click_on(&mut window, "Highlights", 0);
    click_on(&mut window, "Turn off", 0);
    assert!(!is_open(&mut window));
    assert!(window.main.workbench().highlight_rules().is_none());
}

#[test]
fn shortcuts_of_the_window_do_nothing_behind_the_dialog() {
    let mut window = with_dialog();
    window.act(vec![key_with(Key::G, Modifiers::CTRL)]);
    assert!(!window.text().contains("Byte offset"), "Go to opened");
    assert!(is_open(&mut window));
}

#[test]
fn every_control_has_a_name_that_says_its_rule() {
    let mut window = spoken(with_dialog());
    click_on(&mut window, "Add rule", 0);
    let tree = tree(&mut window);
    let names: Vec<String> = [
        Role::TextInput,
        Role::Button,
        Role::CheckBox,
        Role::ComboBox,
    ]
    .into_iter()
    .flat_map(|role| tree.all(role).into_iter().map(name).collect::<Vec<_>>())
    .collect();
    for expected in [
        "Name of the rules",
        "Pattern of rule 2",
        "Move rule 2 up",
        "Move rule 1 down",
        "Remove rule 1",
        "Regex, rule 1",
        "Match case, rule 2",
        "Whole word, rule 1",
        "Style of rule 2",
        "Add rule",
        "Apply",
        "Cancel",
    ] {
        assert!(
            names.iter().any(|name| name == expected),
            "{expected} is not in {names:?}"
        );
    }
}

#[test]
fn in_a_small_window_the_buttons_stay_in_view() {
    let mut window = Window::showing(LOG);
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    click_on(&mut window, "Highlights", 0);
    for _ in 0..8 {
        click_on(&mut window, "Add rule", 0);
    }
    let shown = texts(&window.settle());
    for button in ["Apply", "Cancel"] {
        let place = shown.iter().find(|(_, text)| text == button);
        let Some((place, _)) = place else {
            panic!("{button} is not drawn");
        };
        assert!(
            place.max.y <= sizes::MIN_WINDOW[1] && place.max.x <= sizes::MIN_WINDOW[0],
            "{button} at {place:?}"
        );
    }
}

#[test]
fn each_rule_is_one_line_that_ends_where_the_buttons_end() {
    let mut window = spoken(with_dialog());
    click_on(&mut window, "Add rule", 0);
    let tree = tree(&mut window);
    let bounds = |role: Role, wanted: &str| {
        let node = tree.all(role).into_iter().find(|node| name(node) == wanted);
        node.and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("no {wanted}"))
    };
    let cancel = bounds(Role::Button, "Cancel");
    for number in [1, 2] {
        let pattern = bounds(Role::TextInput, &format!("Pattern of rule {number}"));
        let remove = bounds(Role::Button, &format!("Remove rule {number}"));
        let middle = |bounds: &eframe::egui::accesskit::Rect| (bounds.y0 + bounds.y1) / 2.0;
        assert!(
            (middle(&pattern) - middle(&remove)).abs() <= 2.0,
            "rule {number} is on two lines: {pattern:?} {remove:?}"
        );
        assert!(
            (remove.x1 - cancel.x1).abs() <= f64::from(sizes::SPACE),
            "rule {number} ends at {}, the buttons at {}",
            remove.x1,
            cancel.x1
        );
    }
    let first = bounds(Role::TextInput, "Pattern of rule 1");
    let second = bounds(Role::TextInput, "Pattern of rule 2");
    let gap = second.y0 - first.y1;
    assert!(
        (gap - f64::from(sizes::GAP)).abs() <= 1.0,
        "the rules are {gap} apart"
    );
}
