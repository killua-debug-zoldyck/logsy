//! Tabs, and opening files on screen.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{DroppedFile, Event, HoveredFile, Key, Modifiers, Pos2, Rect, Shape};
use logsy_app::ui::{NEUTRAL_VIOLET, shortcuts, sizes};
use logsy_app::{SessionConfig, TabLimit, WorkbenchConfig};

use crate::log_window::{Window, key, key_with, lines, press, rows};
use crate::support::{all_text, frame, input, must, texts};

const CTRL: Modifiers = Modifiers::CTRL;
const CTRL_SHIFT: Modifiers = Modifiers::CTRL.plus(Modifiers::SHIFT);

/// A window with one tab for each name; each file holds its name.
fn with_tabs(names: &[&str]) -> Window {
    let mut window = Window::new();
    let paths: Vec<_> = names
        .iter()
        .map(|name| window.log(name, name.as_bytes()))
        .collect();
    window.main.open(&paths);
    window.settle();
    window
}

/// The text of the log that is shown.
fn shown(window: &mut Window) -> String {
    let rows = rows(&window.settle());
    rows.first().map(|row| row.1.clone()).unwrap_or_default()
}

/// Where `text` is drawn, the `nth` time.
pub fn place(window: &mut Window, text: &str, nth: usize) -> Rect {
    let texts = texts(&window.settle());
    let found = texts.iter().filter(|(_, drawn)| drawn == text).nth(nth);
    match found {
        Some((rect, _)) => *rect,
        None => panic!("{text:?} is not drawn: {texts:?}"),
    }
}

fn click(window: &mut Window, at: Pos2) {
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![press(at, true)]);
    window.send(vec![press(at, false)]);
    window.settle();
}

pub fn click_on(window: &mut Window, text: &str, nth: usize) {
    let at = place(window, text, nth).center();
    click(window, at);
}

/// Clicks the button or list that screen readers call `name`: the drawn
/// crosses have no text to find, and a list's text can be drawn elsewhere
/// too.
pub fn click_named(window: &mut Window, name: &str) {
    use eframe::egui::accesskit::Role;
    window.ctx.enable_accesskit();
    window.settle();
    let output = window.settle();
    let tree = crate::accessible::Tree::of(&output);
    let bounds = [Role::Button, Role::ComboBox]
        .into_iter()
        .flat_map(|role| tree.all(role))
        .find(|node| crate::accessible::name(node) == name)
        .and_then(|node| node.bounds())
        .unwrap_or_else(|| panic!("no button {name:?}"));
    let at = Pos2::new(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    click(window, at);
}

/// Chooses `item` in the menu `menu` of the menu bar, with the pointer.
pub fn use_menu(window: &mut Window, menu: &str, item: &str) {
    click_on(window, menu, 0);
    click_on(window, item, 0);
}

#[test]
fn a_click_shows_a_tab_and_its_cross_closes_it() {
    let mut window = with_tabs(&["a.log", "b.log", "c.log"]);
    assert_eq!(shown(&mut window), "a.log");
    click_on(&mut window, "c.log", 0);
    assert_eq!(shown(&mut window), "c.log");
    click_named(&mut window, "Close a.log");
    assert_eq!(window.main.workbench().session().tabs().len(), 2);
    assert_eq!(shown(&mut window), "c.log", "another tab was closed");
    click_named(&mut window, "Close c.log");
    assert_eq!(shown(&mut window), "b.log");
}

#[test]
fn only_the_shown_tab_is_underlined() {
    let mut window = with_tabs(&["a.log", "b.log"]);
    click_on(&mut window, "b.log", 0);
    let (other, shown) = (
        place(&mut window, "a.log", 0),
        place(&mut window, "b.log", 0),
    );
    let output = window.settle();
    let is_underlined = |title: Rect| {
        output.shapes.iter().any(|clipped| match &clipped.shape {
            Shape::Rect(line) => {
                line.fill == NEUTRAL_VIOLET.accent
                    && line.rect.height() <= sizes::FOCUS_LINE
                    && line.rect.min.y >= title.max.y
                    && line.rect.x_range().contains(title.center().x)
            }
            _ => false,
        })
    };
    assert!(is_underlined(shown));
    assert!(!is_underlined(other));
}

#[test]
fn shortcuts_switch_close_and_reopen() {
    let mut window = with_tabs(&["a.log", "b.log", "c.log"]);
    let mut after = |key: Key, modifiers: Modifiers| {
        window.act(vec![key_with(key, modifiers)]);
        shown(&mut window)
    };
    assert_eq!(after(Key::Tab, CTRL), "b.log");
    assert_eq!(after(Key::Tab, CTRL_SHIFT), "a.log");
    assert_eq!(after(Key::Tab, CTRL_SHIFT), "c.log", "around the end");
    assert_eq!(after(Key::Tab, CTRL), "a.log");
    assert_eq!(after(Key::W, CTRL), "b.log");
    assert_eq!(after(Key::T, CTRL_SHIFT), "a.log");
}

#[test]
fn every_tab_keeps_its_place() {
    let mut window = Window::new();
    let paths = ["a", "b"].map(|name| window.log(name, &lines(1_000)));
    window.main.open(&paths);
    window.settle();
    let first = window.act(vec![key(Key::PageDown)])[0].0;
    window.act(vec![key_with(Key::Tab, CTRL)]);
    assert_eq!(
        window.act(vec![key(Key::End)]).last().map(|r| r.0),
        Some(1_000)
    );
    assert_eq!(window.act(vec![key_with(Key::Tab, CTRL)])[0].0, first);
    let back = window.act(vec![key_with(Key::Tab, CTRL)]);
    assert_eq!(back.last().map(|row| row.0), Some(1_000));
}

#[test]
fn a_path_is_typed_and_opened_with_enter() {
    let mut window = Window::new();
    let path = window.log("typed.log", b"typed");
    window.act(vec![key_with(Key::O, CTRL)]);
    // As Explorer copies it.
    window.act(vec![Event::Paste(format!("\"{}\"", path.display()))]);
    window.act(vec![key(Key::Enter)]);
    assert_eq!(shown(&mut window), "typed");
}

#[test]
fn typing_a_path_does_not_scroll_the_log_or_close_a_tab() {
    let mut window = Window::showing(&lines(1_000));
    window.act(vec![key_with(Key::O, CTRL)]);
    let rows = window.act(vec![
        Event::Text("w".to_owned()),
        key(Key::W),
        key(Key::End),
        key(Key::PageDown),
        key(Key::ArrowDown),
    ]);
    assert_eq!(rows[0].0, 1);
    assert_eq!(window.main.workbench().session().tabs().len(), 1);
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        panic!("Logsy reads dropped files itself, and never all at once")
    }
}

#[test]
fn dropped_files_and_folders_open() {
    let mut window = Window::new();
    let file = window.log("dropped.log", b"dropped");
    let folder = window.folder.0.join("folder");
    must(fs::create_dir(&folder));
    must(fs::write(folder.join("inside.log"), "inside"));

    let main = &mut window.main;
    let mut hovering = input(Vec::new());
    hovering.hovered_files.push(HoveredFile {
        path: Some(file.clone()),
        ..HoveredFile::default()
    });
    let output = frame(&window.ctx, hovering, |ui| main.draw(ui));
    assert!(all_text(&output).contains("Drop to open"));
    assert!(main.workbench().session().tabs().is_empty(), "not yet");

    let mut dropping = input(Vec::new());
    for path in [file, folder] {
        dropping.dropped_files.push(Arc::new(Dropped(path)));
    }
    drop(frame(&window.ctx, dropping, |ui| main.draw(ui)));
    assert_eq!(shown(&mut window), "dropped");
    let titles = window.main.workbench().session().tab_titles();
    let titles: Vec<_> = titles.into_iter().map(|(_, title)| title).collect();
    assert_eq!(titles, ["dropped.log", "inside.log"]);
}

#[test]
fn a_file_that_failed_can_be_tried_again() {
    let mut window = Window::new();
    let path = window.folder.0.join("later.log");
    window.main.open(&[&path]);
    let text = window.text();
    assert!(text.contains("Not open: later.log"), "{text}");
    assert!(text.contains("does not exist"), "{text}");
    must(fs::write(&path, "here now"));
    click_on(&mut window, "Try again", 0);
    assert_eq!(shown(&mut window), "here now");
}

#[test]
fn what_did_not_fit_is_said_until_it_is_dismissed() {
    let config = WorkbenchConfig {
        session: SessionConfig {
            tabs: must(TabLimit::new(2)),
            ..SessionConfig::default()
        },
        ..WorkbenchConfig::default()
    };
    let mut window = Window::with_config(config);
    for name in ["1", "2", "3", "4"] {
        window.log(name, b"");
    }
    let folder = window.folder.0.clone();
    window.main.open(&[folder]);
    let text = window.text();
    assert!(text.contains("2 files opened"), "{text}");
    assert!(text.contains("2 more were not opened"), "{text}");
    click_on(&mut window, "Dismiss", 0);
    assert!(!window.text().contains("not opened"));
}

#[test]
fn many_tabs_stay_in_one_row_and_the_shown_one_in_view() {
    let names: Vec<String> = (0..60).map(|n| format!("file-{n:02}.log")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut window = with_tabs(&names);
    let row = place(&mut window, "file-00.log", 0).center().y;
    window.act(vec![key_with(Key::Tab, CTRL_SHIFT)]);
    let last = place(&mut window, "file-59.log", 0);
    assert!(last.min.x >= 0.0 && last.max.x <= 1000.0, "{last:?}");
    assert!((last.center().y - row).abs() < 2.0);
}

#[test]
fn every_shortcut_needs_ctrl_or_is_a_function_key_and_is_listed_once() {
    let all: Vec<_> = shortcuts().collect();
    for (index, (shortcut, _, text)) in all.iter().enumerate() {
        let is_function_key = [Key::F1, Key::F2, Key::F3].contains(&shortcut.logical_key);
        assert!(shortcut.modifiers.ctrl || is_function_key, "{text}");
        // Keys that a text field uses together with Ctrl.
        let editing = [
            Key::A,
            Key::C,
            Key::V,
            Key::X,
            Key::Z,
            Key::Y,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::Backspace,
            Key::Delete,
            Key::Home,
            Key::End,
        ];
        assert!(!editing.contains(&shortcut.logical_key), "{text}");
        assert!(!text.is_empty());
        let again = all.iter().skip(index + 1);
        assert!(again.clone().all(|(other, ..)| other != shortcut), "{text}");
    }
}
