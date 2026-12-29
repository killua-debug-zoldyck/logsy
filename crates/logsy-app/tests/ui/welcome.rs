//! The welcome screen: the window with no file open (UI redesign phase 8).
//! It offers every way in with its keys, the recent files, what to try next,
//! and says that Logsy only reads what it opens.

use std::path::PathBuf;

use eframe::egui::accesskit::Role;
use eframe::egui::{HoveredFile, Key, Pos2, Rect, vec2};
use logsy_app::ui::sizes;

use crate::accessible::Tree;
use crate::log_window::{Window, key, key_with};
use crate::support::{all_text, frame, input, texts};
use crate::tabs::click_on;

fn says(window: &mut Window, expected: &str) {
    let text = window.text();
    assert!(text.contains(expected), "{expected:?} is not in {text}");
}

#[test]
fn the_welcome_offers_every_way_in_with_its_keys() {
    let mut window = Window::new();
    for expected in [
        "Open a log",
        "Logsy only reads the files you open; it never changes them.",
        "Open file…",
        "Ctrl+O",
        "Open folder…",
        "Ctrl+Shift+O",
        "Open workspace…",
        "Ctrl+I",
        "Drop files or folders anywhere in this window",
    ] {
        says(&mut window, expected);
    }
}

#[test]
fn the_welcome_says_what_to_try_next() {
    let mut window = Window::new();
    for expected in [
        "Next",
        "Ctrl+F",
        "Ctrl+F2",
        "Ctrl+T",
        "Ctrl+E",
        "Keyboard shortcuts",
    ] {
        says(&mut window, expected);
    }
    // How files are set up is said in the setup drawer, where it applies
    // (UI polish P9), not before any file is open.
    assert!(!window.text().contains("how each file is read"));
}

/// The wordmark and the tagline head the welcome screen (owner decision D8).
#[test]
fn the_welcome_shows_the_wordmark_and_the_tagline() {
    let mut window = Window::new();
    says(&mut window, "logsy.");
    says(&mut window, "Less noise. More signal.");
}

#[test]
fn each_way_in_runs_its_command() {
    for (button, shows) in [
        ("Open file…", "Open a file or folder"),
        ("Open folder…", "Which files"),
        ("Open workspace…", "Opens the files of a saved workspace"),
        ("Keyboard shortcuts", "Close Logsy"),
    ] {
        let mut window = Window::new();
        click_on(&mut window, button, 0);
        says(&mut window, shows);
    }
}

#[test]
fn the_welcome_goes_while_a_file_is_open_and_comes_back_after() {
    let mut window = Window::showing(b"one\n");
    assert!(!window.text().contains("Open a log"));
    window.act(vec![key_with(Key::W, eframe::egui::Modifiers::CTRL)]);
    says(&mut window, "Open a log");
}

#[test]
fn dragging_files_over_the_window_says_what_will_open() {
    let mut window = Window::new();
    let hovered = |paths: &[PathBuf]| {
        let mut events = input(Vec::new());
        for path in paths {
            events.hovered_files.push(HoveredFile {
                path: Some(path.clone()),
                ..HoveredFile::default()
            });
        }
        events
    };
    let one = window.folder.0.join("a.log");
    let two = window.folder.0.join("logs");
    let main = &mut window.main;
    let output = frame(&window.ctx, hovered(&[one.clone(), two]), |ui| {
        main.draw(ui)
    });
    let text = all_text(&output);
    assert!(text.contains("Drop to open a.log and logs"), "{text}");
    assert!(text.contains("a folder opens the files in it"), "{text}");
    // Nothing is opened, or looked at, before the drop.
    assert!(main.workbench().session().tabs().is_empty());
    let output = frame(&window.ctx, hovered(&[one]), |ui| main.draw(ui));
    assert!(all_text(&output).contains("Drop to open a.log"));
}

/// Every control of the welcome that Tab reaches is in view when it has the
/// keyboard, above the status bar, also with recent files below.
#[test]
fn in_the_smallest_window_tab_brings_each_welcome_control_into_view() {
    let mut window = Window::showing(b"one\n");
    window.act(vec![key_with(Key::W, eframe::egui::Modifiers::CTRL)]);
    window.ctx.enable_accesskit();
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    let status = texts(&window.settle())
        .into_iter()
        .find(|(_, text)| text.contains("read-only"))
        .map(|(rect, _)| rect.min.y);
    let Some(status) = status else {
        panic!("the status bar is not drawn");
    };
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    let mut reached = Vec::new();
    window.send(vec![key(Key::Tab)]);
    loop {
        let tree = Tree::of(&window.settle());
        let focus = tree.focus();
        if reached.contains(&focus) {
            break;
        }
        let Some(bounds) = tree.focus_bounds() else {
            panic!("{focus:?} is nowhere");
        };
        let seen = screen.contains_rect(bounds) && bounds.max.y <= status + 0.5;
        assert!(seen, "{focus:?} at {bounds:?}");
        reached.push(focus);
        window.send(vec![key(Key::Tab)]);
    }
    for control in [
        (Role::Button, "Open file…"),
        (Role::Button, "Open folder…"),
        (Role::Button, "Open workspace…"),
        (Role::Button, "Keyboard shortcuts"),
        (Role::Button, "Remove all"),
        (Role::ListBox, "Recent files"),
    ] {
        let found = reached
            .iter()
            .any(|(role, name)| *role == control.0 && name == control.1);
        assert!(found, "{control:?} is not in {reached:?}");
    }
}

#[test]
fn every_key_is_seen_at_once_in_two_columns_of_menus() {
    let mut window = Window::new();
    window.size = vec2(1440.0, 900.0);
    click_on(&mut window, "Keyboard shortcuts", 0);
    let output = window.settle();
    let drawn = texts(&output);
    let place = |text: &str| {
        // The last one drawn: the dialog is over the menu bar's titles.
        let found = drawn.iter().rfind(|(_, one)| one == text);
        found
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("no {text:?}"))
    };
    let (file, search) = (place("File"), place("Search"));
    let help = place("Open the user guide");
    let last = place("Ctrl+Comma");
    // Search heads the second column, beside File.
    assert!(search.min.x > file.max.x + 200.0, "{file:?} {search:?}");
    assert!(
        (search.min.y - file.min.y).abs() < 2.0,
        "{file:?} {search:?}"
    );
    let close = place("Close");
    for seen in [help, last] {
        assert!(seen.max.y < close.min.y, "{seen:?} is under the buttons");
    }
}

#[test]
fn open_file_asks_for_the_path_in_a_labelled_row() {
    let mut window = Window::new();
    click_on(&mut window, "Open file…", 0);
    let drawn = texts(&window.settle());
    let place = |text: &str| {
        let found = drawn.iter().rfind(|(_, one)| one == text);
        found
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("no {text:?}: {drawn:?}"))
    };
    let (label, field) = (place("Path"), place("Path of a file or folder"));
    assert!(label.max.x < field.min.x, "{label:?} {field:?}");
    assert!(
        (label.center().y - field.center().y).abs() < 3.0,
        "{label:?} {field:?}"
    );
}
