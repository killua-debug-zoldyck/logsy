//! The list of recent files on screen. Each window has its own stored
//! list, in its own folder.

use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui::{Event, Key, Modifiers, Rect};
use logsy_app::ui::MainView;
use logsy_platform::{RecentFiles, RecentFilesLimit, load_recent_files, save_recent_files};

use crate::live::wait_for;
use crate::log_window::{RECENT, Window, key, key_with, lines, press, rows};
use crate::support::{must, texts};
use crate::tabs::click_on;

const CTRL: Modifiers = Modifiers::CTRL;

/// The names in the list that is stored for `window`.
fn stored(window: &Window) -> Vec<String> {
    let place = window.folder.0.join(RECENT);
    let loaded = load_recent_files(&place, RecentFilesLimit::default());
    let names = loaded.files.iter().filter_map(Path::file_name);
    names
        .map(|name| name.to_string_lossy().into_owned())
        .collect()
}

/// Opens each file in a tab of its own, one after the other.
fn open(window: &mut Window, names: &[&str]) {
    for name in names {
        let path = window.log(name, &lines(100));
        window.main.open(&[path]);
        window.settle();
    }
}

/// The rows of the list: the texts of each, from the left.
fn listed(window: &mut Window) -> Vec<Vec<String>> {
    let drawn = texts(&window.settle());
    // The heading is lower than the button of the same name.
    let heading = drawn
        .iter()
        .filter(|(rect, text)| text == "Recent files" && rect.min.y > 60.0);
    let top = heading.map(|(rect, _)| rect.max.y).fold(700.0, f32::min);
    let mut found: Vec<(f32, Vec<String>)> = Vec::new();
    for (rect, text) in drawn {
        // Below the heading and the buttons, above the status bar.
        if rect.min.y < top + 25.0 || rect.max.y > 675.0 || text.is_empty() {
            continue;
        }
        match found.last_mut() {
            Some((y, row)) if (*y - rect.center().y).abs() < 3.0 => row.push(text),
            _ => found.push((rect.center().y, vec![text])),
        }
    }
    found.into_iter().map(|(_, row)| row).collect()
}

fn names(window: &mut Window) -> Vec<String> {
    let rows = listed(window).into_iter();
    rows.filter_map(|row| row.into_iter().next()).collect()
}

fn says(window: &mut Window, expected: &str) {
    let text = window.text();
    assert!(text.contains(expected), "{expected:?} is not in {text}");
}

/// A new window that has the folder of `old`, as after a restart.
fn restarted(old: Window) -> Window {
    let Window { main, folder, .. } = old;
    must(main.shutdown());
    let mut window = Window::in_folder(folder);
    window.settle();
    window
}

#[test]
fn files_come_in_the_order_they_were_looked_at() {
    let mut window = Window::new();
    open(&mut window, &["a.log", "b.log", "c.log"]);
    click_on(&mut window, "a.log", 0);
    window.act(vec![key_with(Key::R, CTRL)]);
    assert_eq!(names(&mut window), ["a.log", "c.log", "b.log"]);
    let states: Vec<_> = listed(&mut window)
        .into_iter()
        .map(|row| row[1].clone())
        .collect();
    assert_eq!(states, ["open", "open", "open"]);
    // A tab that was never shown is listed last.
    let paths = ["d.log", "e.log"].map(|name| window.log(name, b"x\n"));
    window.main.open(&paths);
    let expected = ["d.log", "a.log", "c.log", "b.log", "e.log"];
    assert_eq!(names(&mut window), expected);
}

#[test]
fn the_list_survives_a_restart_and_opens_files() {
    let mut window = Window::new();
    open(&mut window, &["a.log", "b.log"]);
    let mut window = restarted(window);
    assert_eq!(stored(&window), ["b.log", "a.log"]);
    // The empty window offers them.
    says(&mut window, "Open a log");
    assert_eq!(names(&mut window), ["b.log", "a.log"]);
    assert_eq!(
        listed(&mut window)[0].len(),
        2,
        "nobody looked at the files"
    );
    click_on(&mut window, "a.log", 0);
    assert_eq!(rows(&window.settle()).last().map(|row| row.0), Some(100));
    assert_eq!(window.main.workbench().session().tabs().len(), 1);
    assert!(!window.text().contains("Open a log"));
}

#[test]
fn the_list_works_with_the_keyboard_alone() {
    let mut window = Window::new();
    open(&mut window, &["a.log", "b.log"]);
    let mut window = restarted(window);
    window.act(vec![key_with(Key::R, CTRL)]);
    window.act(vec![key(Key::End)]);
    window.act(vec![key(Key::Enter)]);
    let title = |window: &Window| {
        let session = window.main.workbench().session();
        session.tab_titles().first().map(|(_, title)| title.clone())
    };
    assert_eq!(title(&window).as_deref(), Some("a.log"));
    // The list closes, and the log has the keyboard.
    let shown = window.act(vec![key(Key::Home)]);
    assert_eq!(shown[0].0, 1);
    assert!(!window.text().contains("Remove all"));
    // Escape closes it as well; Ctrl + R shows it again rather than closing
    // it.
    window.act(vec![key_with(Key::R, CTRL)]);
    window.act(vec![key_with(Key::R, CTRL)]);
    says(&mut window, "Remove all");
    window.act(vec![key(Key::Escape)]);
    assert!(!window.text().contains("Remove all"));
}

#[test]
fn missing_files_are_shown_as_such_and_stay() {
    let mut window = Window::new();
    open(&mut window, &["gone.log", "there.log", "folder.log"]);
    let mut window = restarted(window);
    must(fs::remove_file(window.folder.0.join("gone.log")));
    must(fs::remove_file(window.folder.0.join("folder.log")));
    must(fs::create_dir(window.folder.0.join("folder.log")));
    window.act(vec![key_with(Key::R, CTRL)]);
    wait_for(&mut window, "missing");
    wait_for(&mut window, "is a folder now");
    let rows = listed(&mut window);
    let find = |name: &str| rows.iter().find(|row| row[0] == name).cloned();
    assert_eq!(
        find("gone.log").map(|row| row[1].clone()),
        Some("missing".into())
    );
    assert_eq!(find("there.log").map(|row| row.len()), Some(2), "no state");
    // Opening it says why it is not open, and it stays in the list.
    click_on(&mut window, "gone.log", 0);
    says(&mut window, "This file is not open");
    assert!(stored(&window).contains(&"gone.log".to_owned()));
}

#[test]
fn a_closed_file_is_reopened_from_the_list() {
    let mut window = Window::new();
    open(&mut window, &["a.log", "b.log"]);
    window.act(vec![key_with(Key::W, CTRL)]);
    window.act(vec![key_with(Key::R, CTRL)]);
    let rows = listed(&mut window);
    assert_eq!(rows[1][..2], ["b.log", "closed in this session"]);
    window.act(vec![key(Key::End)]);
    window.act(vec![key(Key::Enter)]);
    assert_eq!(window.main.workbench().session().sources().len(), 2);
    let history = window.main.workbench().session().history();
    assert_eq!(history.iter().count(), 2, "it is the same source");
}

#[test]
fn one_file_or_all_are_removed() {
    let mut window = Window::new();
    open(&mut window, &["a.log", "b.log", "c.log"]);
    window.act(vec![key_with(Key::R, CTRL)]);
    window.act(vec![key(Key::Home)]);
    window.act(vec![key(Key::Delete)]);
    assert_eq!(names(&mut window), ["b.log", "a.log"], "also an open one");
    window.act(vec![key(Key::End)]);
    click_on(&mut window, "Remove", 0);
    assert_eq!(names(&mut window), ["b.log"]);
    click_on(&mut window, "Remove all", 0);
    assert!(names(&mut window).is_empty());
    says(&mut window, "No recent files");
    let window = restarted(window);
    assert!(stored(&window).is_empty());
    assert!(window.folder.0.join("c.log").exists(), "no file is deleted");
}

#[test]
fn a_damaged_list_is_said_and_kept_aside() {
    let window = Window::new();
    let Window { main, folder, .. } = window;
    must(main.shutdown());
    must(fs::write(folder.0.join(RECENT), "this is no list"));
    let mut window = Window::in_folder(folder);
    wait_for(&mut window, "The list of recent files starts empty");
    open(&mut window, &["a.log"]);
    wait_for(&mut window, "recent.toml.corrupt-1");
    let kept = window.folder.0.join(format!("{RECENT}.corrupt-1"));
    assert_eq!(must(fs::read_to_string(kept)), "this is no list");
    assert_eq!(stored(&window), ["a.log"]);
}

#[test]
fn a_hostile_name_is_shown_safely() {
    let window = Window::new();
    let Window { main, folder, .. } = window;
    must(main.shutdown());
    let mut files = RecentFiles::default();
    must(files.used(&folder.0.join("a\u{202e}gol.exe")));
    must(save_recent_files(&folder.0.join(RECENT), &files));
    let mut window = Window::in_folder(folder);
    assert_eq!(names(&mut window), ["aU+202Egol.exe"]);
}

#[test]
fn the_panel_and_the_empty_window_do_not_show_the_list_twice() {
    let mut window = Window::new();
    open(&mut window, &["a.log"]);
    let mut window = restarted(window);
    let count = |window: &mut Window| {
        let drawn = texts(&window.settle());
        drawn.iter().filter(|(_, text)| text == "a.log").count()
    };
    assert_eq!(count(&mut window), 1);
    window.act(vec![key_with(Key::R, CTRL)]);
    assert_eq!(count(&mut window), 1);
}

#[test]
fn a_click_on_a_file_in_the_panel_opens_it() {
    let mut window = Window::new();
    open(&mut window, &["a.log", "b.log"]);
    window.act(vec![key_with(Key::R, CTRL)]);
    let drawn = texts(&window.settle());
    let row = drawn.iter().rfind(|(_, text)| text == "a.log");
    let at = row.map_or(Rect::ZERO, |(rect, _)| *rect).center();
    window.act(vec![Event::PointerMoved(at)]);
    window.act(vec![press(at, true)]);
    window.act(vec![press(at, false)]);
    let session = window.main.workbench().session();
    let shown = session.active().and_then(|tab| session.tab(tab)?.source());
    let shown = shown.and_then(|source| session.source(source));
    assert_eq!(shown.map(|source| source.label()), Some("a.log"));
}

#[test]
fn a_window_with_recent_files_is_idle() {
    let mut window = Window::new();
    open(&mut window, &["a.log"]);
    let mut window = restarted(window);
    for _ in 0..2 {
        let output = window.settle();
        for viewport in output.viewport_output.values() {
            assert!(
                viewport.repaint_delay > std::time::Duration::from_secs(3_600),
                "{:?}",
                window.ctx.repaint_causes()
            );
        }
        window.act(vec![key_with(Key::R, CTRL)]);
    }
}

#[test]
fn a_list_that_cannot_be_stored_is_said_on_screen() {
    let mut window = Window::new();
    open(&mut window, &["a.log"]);
    let place: PathBuf = window.folder.0.join(RECENT);
    must(fs::remove_file(&place));
    must(fs::create_dir(&place));
    let path = window.log("b.log", b"x\n");
    window.main.open(&[path]);
    wait_for(&mut window, "could not");
    let Window { main, folder, .. } = window;
    let main: MainView = main;
    // It was tried, said, and nothing was used since.
    must(main.shutdown());
    assert!(folder.0.join(RECENT).is_dir());
}

#[test]
fn a_file_that_is_opened_again_after_removing_it_is_listed_again() {
    let mut window = Window::new();
    open(&mut window, &["a.log"]);
    window.act(vec![key_with(Key::R, CTRL)]);
    click_on(&mut window, "Remove all", 0);
    assert!(stored(&window).is_empty());
    window.act(vec![key_with(Key::W, CTRL)]);
    let ctrl_shift = Modifiers::CTRL.plus(Modifiers::SHIFT);
    window.act(vec![key_with(Key::T, ctrl_shift)]);
    assert_eq!(names(&mut window), ["a.log"]);
}
