//! The order in which Tab goes through the parts of the window (UI redesign
//! phase 8): menu bar, row of tabs, sources sidebar, Events chart, log,
//! search bar, then results panel. The status bar has no control.

use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};

use crate::accessible::Tree;
use crate::frequency::counted;
use crate::log_window::{key, key_with};
use crate::timeline_support::{quick, two_logs};

/// The part of the window that a control is in, by its role and name.
fn part(role: Role, name: &str) -> &'static str {
    match (role, name) {
        (Role::MenuItem, _) => "menu bar",
        (Role::Tab, "a.log" | "b.log") => "row of tabs",
        (_, "Close a.log" | "Close b.log" | "Following" | "Highlights" | "Reader settings") => {
            "row of tabs"
        }
        (_, "Resize panel") => "sidebar",
        (_, name) if name.ends_with("Set up how it is read") => "sidebar",
        (Role::Figure, _) => "Events chart",
        (_, name) if name.contains("Events chart") => "Events chart",
        (_, "Count again" | "How sources are read") => "Events chart",
        (Role::ListBox, name) if name.starts_with("Log ") => "log",
        (_, "Text to search for" | "Match case" | "Whole word" | "Regex" | "Search") => {
            "search bar"
        }
        (Role::Tab, "Matches" | "Bookmarks" | "Chart records") => "results panel",
        _ => panic!("{role:?} {name:?} is in no part"),
    }
}

#[test]
fn tab_goes_through_the_parts_of_the_window_from_the_top_down() {
    let (mut window, ..) = two_logs(quick(), 20);
    window.open_sidebar();
    window.ctx.enable_accesskit();
    window.act(vec![key_with(Key::E, Modifiers::CTRL)]);
    counted(&mut window);
    window.act(vec![key(Key::F10)]);
    let mut reached = Vec::new();
    loop {
        let focus = Tree::of(&window.settle()).focus();
        if reached.contains(&focus) {
            break;
        }
        reached.push(focus);
        window.send(vec![key(Key::Tab)]);
    }
    let mut parts: Vec<&str> = Vec::new();
    for (role, name) in &reached {
        let part = part(*role, name);
        if parts.last() != Some(&part) {
            parts.push(part);
        }
    }
    assert_eq!(
        parts,
        [
            "menu bar",
            "row of tabs",
            "sidebar",
            "Events chart",
            "log",
            "search bar",
            "results panel",
        ],
        "{reached:?}"
    );
}
