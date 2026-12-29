//! The results panel below the search bar (UI redesign phase 4): today's lists
//! as tabs, which of them are always there, and results of another file.

use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};

use crate::accessible::{Tree, name, spoken, tree};
use crate::log_window::{Window, key, key_with, lines};
use crate::search::search;
use crate::tabs::click_on;

const CTRL: Modifiers = Modifiers::CTRL;

/// The names of the panel's tabs, from left to right.
fn tabs(window: &mut Window) -> Vec<String> {
    let tree = tree(window);
    let lists = tree.all(Role::TabList);
    let panel = lists.iter().find(|list| name(list) == "Lists");
    let Some(panel) = panel else {
        panic!("there is no panel of lists");
    };
    let children = panel.children().iter().map(|id| tree.node(*id));
    let tabs = children.filter(|node| node.role() == Role::Tab);
    tabs.map(name).collect()
}

/// Where the log ends.
fn log_bottom(window: &mut Window) -> f32 {
    let tree = tree(window);
    let log = tree.all(Role::ListBox);
    let log = log.iter().find(|node| name(node).starts_with("Log "));
    log.and_then(|log| log.bounds())
        .map_or(0.0, |b| b.y1 as f32)
}

#[test]
fn matches_bookmarks_and_chart_records_are_always_tabs() {
    let mut window = spoken(Window::showing(&lines(500)));
    assert_eq!(tabs(&mut window), ["Matches", "Bookmarks", "Chart records"]);
    search(&mut window, "line 4");
    assert_eq!(tabs(&mut window), ["Matches", "Bookmarks", "Chart records"]);
}

#[test]
fn with_nothing_in_any_tab_the_panel_is_only_its_tab_row() {
    let mut window = spoken(Window::showing(&lines(500)));
    let alone = log_bottom(&mut window);
    search(&mut window, "line 4");
    let with_results = log_bottom(&mut window);
    assert!(with_results + 100.0 < alone, "{with_results} {alone}");
    window.act(vec![key(Key::Escape)]);
    assert_eq!(log_bottom(&mut window), alone, "it shrinks again");
}

#[test]
fn recent_files_are_a_tab_while_asked_for() {
    let mut window = spoken(Window::showing(&lines(500)));
    window.act(vec![key_with(Key::R, CTRL)]);
    assert!(tabs(&mut window).contains(&"Recent files".to_owned()));
    assert_eq!(
        tree(&mut window).focus(),
        (Role::ListBox, "Recent files".to_owned())
    );
    // Asking again shows it again rather than closing it.
    window.act(vec![key_with(Key::F, CTRL)]);
    window.act(vec![key_with(Key::R, CTRL)]);
    assert_eq!(
        tree(&mut window).focus(),
        (Role::ListBox, "Recent files".to_owned())
    );
    window.act(vec![key(Key::Escape)]);
    assert!(!tabs(&mut window).contains(&"Recent files".to_owned()));
    // Its cross closes it as well.
    window.act(vec![key_with(Key::R, CTRL)]);
    crate::tabs::click_named(&mut window, "Close Recent files");
    assert!(!tabs(&mut window).contains(&"Recent files".to_owned()));
}

#[test]
fn ctrl_b_shows_the_bookmarks_and_gives_them_the_keyboard_each_time() {
    let mut window = spoken(Window::showing(&lines(500)));
    for _ in 0..2 {
        window.act(vec![key_with(Key::F, CTRL)]);
        window.act(vec![key_with(Key::B, CTRL)]);
        assert_eq!(
            tree(&mut window).focus(),
            (Role::ListBox, "Bookmarks".to_owned())
        );
        let tree = tree(&mut window);
        let tab = tree.all(Role::Tab);
        let tab = tab.iter().find(|tab| name(tab) == "Bookmarks");
        assert!(tab.is_some_and(|tab| tab.is_selected() == Some(true)));
    }
}

#[test]
fn ending_a_search_shows_the_tab_that_was_shown_before_it() {
    let mut window = spoken(Window::showing(&lines(500)));
    window.act(vec![key_with(Key::F2, CTRL)]);
    window.act(vec![key_with(Key::B, CTRL)]);
    search(&mut window, "line 4");
    assert_eq!(selected(&mut window), "Matches");
    window.act(vec![key(Key::Escape)]);
    assert_eq!(selected(&mut window), "Bookmarks");
}

/// The tab of the panel that is shown.
fn selected(window: &mut Window) -> String {
    let tree: Tree = tree(window);
    let lists = tree.all(Role::TabList);
    let panel = lists.iter().find(|list| name(list) == "Lists");
    let tabs = panel
        .map(|panel| panel.children().to_vec())
        .unwrap_or_default();
    let tabs = tabs.into_iter().map(|id| tree.node(id));
    let tab = tabs.into_iter().find(|tab| tab.is_selected() == Some(true));
    tab.map(name).unwrap_or_default()
}

#[test]
fn results_of_another_file_say_whose_they_are_and_search_this_one() {
    let mut window = Window::showing(&lines(500));
    search(&mut window, "line 4");
    let other = window.log("other.log", &lines(50));
    window.main.open(&[other]);
    let text = window.text();
    assert!(text.contains("These matches are in app.log."), "{text}");
    assert!(text.contains("line 40"), "the list stays");
    click_on(&mut window, "Search this file", 0);
    let shown = window
        .main
        .workbench_mut()
        .view()
        .map(|view| view.source.id());
    let search = window.main.workbench().active_search();
    assert_eq!(search.map(|one| one.source()), shown);
    assert!(window.text().contains("Match 1 of 11"));
}

#[test]
fn an_empty_tab_says_what_it_lists() {
    let mut window = Window::showing(&lines(50));
    click_on(&mut window, "Chart records", 0);
    assert!(
        window
            .text()
            .contains("The records behind part of a chart are listed here")
    );
    click_on(&mut window, "Matches", 0);
    let text = window.text();
    for said in [
        "Enter",
        "Search the file that is shown",
        "F3",
        "Next match",
        "Shift + F3",
        "Previous match",
    ] {
        assert!(text.contains(said), "{said:?} is not in {text}");
    }
}
