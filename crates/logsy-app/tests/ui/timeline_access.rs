//! What screen readers and keyboard users get of the timeline and of the
//! dialog that says how sources are read.

use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
use logsy_app::WorkbenchConfig;

use crate::accessible::{assert_reached, name, reached_by_tab, spoken, tree};
use crate::log_window::{Window, key, key_with};
use crate::timeline_support::{built, open, show_timeline, text_log, two_logs};

#[test]
fn the_timeline_is_a_list_of_the_rows_in_view() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 500);
    show_timeline(&mut window);
    let mut window = spoken(window);
    let tree_now = tree(&mut window);
    assert_eq!(tree_now.focus(), (Role::ListBox, "Timeline".to_owned()));
    let list = tree_now.one(Role::ListBox);
    assert_eq!(list.size_of_set(), Some(1000));
    let items = tree_now.all(Role::ListBoxOption);
    assert_eq!(
        name(items[0]),
        "2026-03-01T09:00:00.000Z, a.log, info, 2026-03-01 09:00:00.000 INFO text 0"
    );
    assert!(items.len() < 40, "{}", items.len());
    window.act(vec![key(Key::End)]);
    let tree_now = tree(&mut window);
    let active = tree_now.one(Role::ListBox).active_descendant();
    let active = active.map(|id| name(tree_now.node(id)));
    assert!(active.is_some_and(|text| text.contains("b.log") && text.contains("json 499")));
}

#[test]
fn tab_reaches_every_control_of_the_timeline_and_shows_where_it_is() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 500);
    show_timeline(&mut window);
    crate::timeline_support::show_filters(&mut window);
    let mut window = spoken(window);
    let reached = reached_by_tab(&mut window);
    let from = "Events from this time on, in UTC: YYYY-MM-DD HH:MM";
    let before = "Events before this time, in UTC: YYYY-MM-DD HH:MM";
    let expected = [
        (Role::ListBox, "Timeline"),
        (Role::MenuItem, "File"),
        (Role::MenuItem, "Edit"),
        (Role::MenuItem, "View"),
        (Role::MenuItem, "Search"),
        (Role::MenuItem, "Analyze"),
        (Role::MenuItem, "Bookmarks"),
        (Role::MenuItem, "Help"),
        (Role::Tab, "a.log"),
        (Role::Button, "Close a.log"),
        (Role::Tab, "b.log"),
        (Role::Button, "Close b.log"),
        (Role::Tab, "Timeline"),
        (Role::Button, "Close Timeline"),
        (Role::Button, "Build again"),
        (Role::Button, "How sources are read"),
        (Role::TextInput, "Text in the event"),
        (Role::CheckBox, "Match case"),
        (Role::CheckBox, "Regex"),
        (Role::Button, "Apply filters"),
        (Role::Button, "Clear filters"),
        (Role::Button, "Hide the sources, levels and times"),
        (Role::CheckBox, "a.log"),
        (Role::CheckBox, "b.log"),
        (Role::CheckBox, "trace"),
        (Role::CheckBox, "debug"),
        (Role::CheckBox, "info"),
        (Role::CheckBox, "warning"),
        (Role::CheckBox, "error"),
        (Role::CheckBox, "critical"),
        (Role::CheckBox, "no level"),
        (Role::TextInput, from),
        (Role::TextInput, before),
    ];
    assert_reached(&reached, &expected);
}

#[test]
fn the_filters_work_by_keyboard() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 10);
    show_timeline(&mut window);
    crate::timeline_support::show_filters(&mut window);
    let mut window = spoken(window);
    let tab_to = |window: &mut Window, wanted: &str| {
        for _ in 0..50 {
            if tree(window).focus().1 == wanted {
                return;
            }
            window.send(vec![key(Key::Tab)]);
        }
        panic!("{wanted} is not reached");
    };
    tab_to(&mut window, "b.log");
    // The tab of b.log comes first; the box of the filter has its name too.
    window.send(vec![key(Key::Tab)]);
    tab_to(&mut window, "b.log");
    assert_eq!(tree(&mut window).focus().0, Role::CheckBox);
    window.act(vec![key(Key::Space)]);
    window.act(vec![key_with(Key::Tab, Modifiers::SHIFT)]);
    for _ in 0..8 {
        if tree(&mut window).focus().1 == "Text in the event" {
            break;
        }
        window.act(vec![key_with(Key::Tab, Modifiers::SHIFT)]);
    }
    tab_to(&mut window, "Text in the event");
    window.act(vec![eframe::egui::Event::Text("text 1".to_owned())]);
    window.act(vec![key(Key::Enter)]);
    built(&mut window);
    assert!(window.text().contains("Hidden by the source filter: 10"));
    assert!(window.text().contains("1 entry of 20 events"));
}

#[test]
fn the_dialog_has_a_name_and_tab_stays_in_it() {
    let mut window = Window::new();
    open(&mut window, "a.log", &text_log(5));
    window.send(vec![key_with(Key::T, Modifiers::CTRL)]);
    crate::live::wait_for(&mut window, "Needs a time zone");
    let mut window = spoken(window);
    assert_eq!(
        name(tree(&mut window).one(Role::Dialog)),
        "How sources are read"
    );
    let reached = reached_by_tab(&mut window);
    let expected = [
        (Role::ComboBox, "Profile of a.log"),
        (
            Role::Button,
            "Use the suggested profile, Generic timestamped text, for a.log",
        ),
        (Role::Button, "Open the setup of a.log"),
        (Role::Button, "Apply"),
        (Role::Button, "Cancel"),
        // The cross in the header, which closes as Escape does.
        (Role::Button, "Close How sources are read"),
    ];
    assert_reached(&reached, &expected);
}
