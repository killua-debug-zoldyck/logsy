//! The table "How sources are read", in which the user says how each
//! source is read over time (a table since UI redesign phase 5).

use eframe::egui::accesskit::{Node, Role, TreeUpdate};
use eframe::egui::{Event, FullOutput, Key, Modifiers};
use logsy_app::TimelineStage;
use logsy_parser::BuiltinProfile;

use crate::log_window::{Window, key, key_with};
use crate::support::{all_text, texts};
use crate::tabs::click_on;
use crate::timeline_support::{
    built, click, json_log, open, says, show_timeline, text_log, timeline_rows,
};

/// A window with a text log, whose profile needs a zone, and a JSON log,
/// with no choice for either; the dialog is open.
fn asked() -> Window {
    let mut window = Window::new();
    open(&mut window, "a.log", &text_log(10));
    open(&mut window, "b.log", &json_log(10));
    window.send(vec![key_with(Key::T, Modifiers::CTRL)]);
    wait_for_suggestions(&mut window);
    window
}

/// Waits until both suggestions are there: the JSON log's needs nothing
/// more, the text log's needs a time zone.
fn wait_for_suggestions(window: &mut Window) {
    crate::live::wait_for(window, "Use all suggestions (1)");
    crate::live::wait_for(window, "Needs a time zone");
}

fn chosen(window: &Window) -> Vec<(Option<BuiltinProfile>, Option<String>, Option<i32>)> {
    let sources = window.main.workbench().session().sources();
    sources
        .iter()
        .map(|source| {
            let reading = source.reading();
            (
                reading.builtin(),
                reading.time_zone.clone(),
                reading.reference_year,
            )
        })
        .collect()
}

fn node_of(output: &FullOutput) -> (Role, String) {
    let Some(tree) = &output.platform_output.accesskit_update else {
        panic!("there is no tree");
    };
    let node = node(tree, tree.focus);
    (node.role(), node.label().unwrap_or_default().to_owned())
}

fn node(tree: &TreeUpdate, id: eframe::egui::accesskit::NodeId) -> &Node {
    match tree.nodes.iter().find(|(other, _)| *other == id) {
        Some((_, node)) => node,
        None => panic!("{id:?} is missing"),
    }
}

/// Presses Tab until the control called `name` has the keyboard.
fn tab_to(window: &mut Window, name: &str) {
    let mut seen = Vec::new();
    for _ in 0..40 {
        let focus = node_of(&window.settle());
        if focus.1 == name {
            return;
        }
        seen.push(focus);
        window.send(vec![key(Key::Tab)]);
    }
    panic!("{name:?} is not reached: {seen:?}");
}

#[test]
fn suggestions_are_shown_and_nothing_is_chosen_by_them() {
    let mut window = asked();
    says(&mut window, "How sources are read");
    says(&mut window, "2 open sources · 0 read · 2 not read.");
    says(&mut window, "Set up");
    assert_eq!(chosen(&window), [(None, None, None), (None, None, None)]);
    let shown = texts(&window.settle());
    let unchosen = shown.iter().filter(|(_, text)| text == "Not read");
    assert_eq!(unchosen.count(), 2);
}

#[test]
fn by_keyboard_a_suggestion_is_used_a_zone_typed_and_the_timeline_built() {
    let mut window = asked();
    window.ctx.enable_accesskit();
    window.settle();
    tab_to(
        &mut window,
        "Use the suggested profile, Generic timestamped text, for a.log",
    );
    window.act(vec![key(Key::Enter)]);
    // The keyboard goes to the time zone that the profile needs.
    assert_eq!(node_of(&window.settle()).1, "Time zone of a.log");
    window.act(vec![Event::Text("UTC".to_owned())]);
    tab_to(&mut window, "Profile of b.log");
    window.act(vec![key(Key::Enter)]);
    tab_to(&mut window, "JSON Lines");
    window.act(vec![key(Key::Enter)]);
    tab_to(&mut window, "Apply");
    window.act(vec![key(Key::Enter)]);
    built(&mut window);
    assert_eq!(
        chosen(&window),
        [
            (
                Some(BuiltinProfile::GenericText),
                Some("UTC".to_owned()),
                None
            ),
            (Some(BuiltinProfile::JsonLines), None, None),
        ]
    );
    says(&mut window, "20 entries");
}

#[test]
fn escape_and_cancel_keep_what_was_chosen() {
    let mut window = asked();
    click(&mut window, "Use");
    window.act(vec![key(Key::Escape)]);
    assert!(!window.text().contains("Use all suggestions"));
    assert_eq!(chosen(&window)[0].0, None);
    click(&mut window, "How sources are read");
    wait_for_suggestions(&mut window);
    click(&mut window, "Use");
    click(&mut window, "Cancel");
    assert!(!window.text().contains("Use all suggestions"));
    assert_eq!(chosen(&window)[0].0, None);
    let stage = window
        .main
        .workbench()
        .timeline()
        .map(|one| one.stage().clone());
    assert_eq!(stage, Some(TimelineStage::Waiting));
    says(&mut window, "No source has a profile yet.");
}

#[test]
fn a_zone_or_year_that_cannot_be_used_is_said_beside_its_source() {
    let mut window = asked();
    click(&mut window, "Use");
    click(&mut window, "Time zone");
    window.act(vec![Event::Text("Nowhere/Town".to_owned())]);
    click(&mut window, "Apply");
    says(&mut window, "a.log: ");
    says(&mut window, "Nowhere/Town");
    says(&mut window, "Use all suggestions");
    assert_eq!(chosen(&window)[0].0, None, "nothing is taken in part");
}

#[test]
fn choosing_again_builds_the_timeline_again() {
    let mut window = asked();
    // Both suggestions, and the zone that the first one needs. The first
    // "Use" is gone once it is used.
    click_on(&mut window, "Use", 0);
    click_on(&mut window, "Use", 0);
    click(&mut window, "Time zone");
    window.act(vec![Event::Text("UTC".to_owned())]);
    click(&mut window, "Apply");
    let shown = timeline_rows(&built(&mut window));
    assert!(
        shown[0].starts_with("2026-03-01T09:00:00.000Z"),
        "{shown:?}"
    );
    click(&mut window, "How sources are read");
    crate::live::wait_for(&mut window, "Use all suggestions");
    click(&mut window, "UTC");
    // egui selects all with the command key, which is Ctrl on Windows.
    let all = Modifiers {
        command: true,
        ..Modifiers::CTRL
    };
    window.act(vec![key_with(Key::A, all)]);
    window.act(vec![Event::Text("+01:00".to_owned())]);
    window.act(vec![key(Key::Enter)]);
    let shown = timeline_rows(&built(&mut window));
    assert!(
        shown[0].starts_with("2026-03-01T08:00:00.000Z"),
        "{shown:?} {}",
        all_text(&window.settle())
    );
    // A chosen source is not asked again.
    let output = show_timeline(&mut window);
    assert!(!all_text(&output).contains("Use all suggestions"));
}

#[test]
fn a_file_that_is_not_open_is_not_looked_at_for_ever() {
    let mut window = Window::new();
    let gone = window.folder.0.join("gone.log");
    window.main.open(&[gone]);
    window.settle();
    window.send(vec![key_with(Key::T, Modifiers::CTRL)]);
    let text = window.text();
    assert!(text.contains("Cannot be read: "), "{text}");
    assert!(!text.contains("Looking at the file"), "{text}");
    // Nothing to filter by either.
    assert!(!text.contains("Sources:"), "{text}");
}

#[test]
fn asking_again_while_it_is_open_keeps_what_is_entered() {
    let mut window = asked();
    click_on(&mut window, "Use", 0);
    click(&mut window, "Time zone");
    window.act(vec![Event::Text("+02:00".to_owned())]);
    window.act(vec![key_with(Key::T, Modifiers::CTRL)]);
    says(&mut window, "+02:00");
}

#[test]
fn a_source_closed_behind_the_dialog_does_not_stop_the_others() {
    let mut window = asked();
    click_on(&mut window, "Use", 1);
    let session = window.main.workbench_mut().session_mut();
    let tab = session.tabs()[0].id();
    session.close(tab);
    window.settle();
    click(&mut window, "Apply");
    assert!(
        !window.text().contains("Use all suggestions"),
        "the dialog is closed"
    );
    assert_eq!(
        chosen(&window),
        [(Some(BuiltinProfile::JsonLines), None, None)]
    );
}

#[test]
fn the_dialog_does_not_say_what_reads_with_the_choices() {
    let mut window = asked();
    let text = window.text();
    assert!(
        text.contains("A file that is not read is left out of the timeline and charts."),
        "{text}"
    );
    assert!(!text.contains("Not in the timeline"), "{text}");
    assert!(!text.contains("is not in the timeline"), "{text}");
}

#[test]
fn use_all_suggestions_sets_only_the_rows_that_need_nothing_more() {
    let mut window = asked();
    click(&mut window, "Use all suggestions (1)");
    says(&mut window, "Use all suggestions (0)");
    // The text log's suggestion needs a time zone: its row is left as it is.
    says(&mut window, "Needs a time zone");
    click(&mut window, "Apply");
    assert_eq!(
        chosen(&window),
        [
            (None, None, None),
            (Some(BuiltinProfile::JsonLines), None, None)
        ]
    );
}

#[test]
fn the_setup_of_a_row_opens_its_drawer_with_what_was_entered() {
    let mut window = asked();
    click_on(&mut window, "Use", 0);
    click_on(&mut window, "Setup…", 0);
    crate::live::wait_for(&mut window, "How a.log is read");
    says(&mut window, "Before Apply: its times have no offset");
    assert_eq!(chosen(&window)[0].0, None, "nothing was applied");
}

#[test]
fn the_sources_are_one_table_and_the_buttons_are_at_its_foot() {
    let mut window = asked();
    window.ctx.enable_accesskit();
    window.settle();
    let output = window.settle();
    let tree = crate::accessible::Tree::of(&output);
    let bounds = |role: Role, wanted: &str| {
        let node = tree.all(role).into_iter();
        let node = node
            .into_iter()
            .find(|node| crate::accessible::name(node) == wanted);
        node.and_then(Node::bounds)
            .unwrap_or_else(|| panic!("no {wanted}"))
    };
    let first = bounds(Role::ComboBox, "Profile of a.log");
    let second = bounds(Role::ComboBox, "Profile of b.log");
    assert_eq!(first.x0, second.x0, "the profiles do not line up");
    let gap = second.y0 - first.y1;
    assert!(gap >= 8.0, "the rows are {gap} apart");
    let apply = bounds(Role::Button, "Apply");
    let setup = bounds(Role::Button, "Open the setup of b.log");
    assert!(apply.y0 > setup.y1, "Apply is not under the table");
    // In the footer, at the right, as in every dialog.
    let cancel = bounds(Role::Button, "Cancel");
    let close = bounds(Role::Button, "Close How sources are read");
    assert!((cancel.x1 - close.x1).abs() <= 1.0, "{cancel:?} {close:?}");
}
