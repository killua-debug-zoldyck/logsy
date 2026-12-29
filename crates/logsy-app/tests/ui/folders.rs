//! Opening a folder with masks, its progress, and the list of what was left
//! out.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use eframe::egui::{Event, Key, Modifiers};

use crate::log_window::{Window, key, key_with, rows};
use crate::support::{must, texts};
use crate::tabs::{click_on, use_menu};

const CTRL_SHIFT: Modifiers = Modifiers::CTRL.plus(Modifiers::SHIFT);

/// A folder with these files, each holding its name.
fn folder_with(window: &Window, names: &[&str]) -> PathBuf {
    let folder = window.folder.0.join("logs");
    must(fs::create_dir_all(folder.join("sub")));
    for name in names {
        must(fs::write(folder.join(name), name));
    }
    folder
}

/// Enters `text` into the field that has the keyboard, and goes to the next.
fn enter(window: &mut Window, text: &str) {
    // As Windows sends it: egui's fields look at `command`.
    let ctrl = Modifiers::CTRL.plus(Modifiers::COMMAND);
    window.act(vec![key_with(Key::A, ctrl)]);
    if text.is_empty() {
        window.act(vec![key(Key::Delete)]);
    } else {
        window.act(vec![Event::Text(text.to_owned())]);
    }
    window.act(vec![key(Key::Tab)]);
}

fn titles(window: &Window) -> Vec<String> {
    let titles = window.main.workbench().session().tab_titles();
    titles.into_iter().map(|(_, title)| title).collect()
}

fn says(window: &mut Window, expected: &str) {
    let text = window.text();
    assert!(text.contains(expected), "{expected:?} is not in {text}");
}

/// Makes `link` a junction that leads to `target`.
fn junction(link: &PathBuf, target: &PathBuf) {
    let made = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .output();
    assert!(must(made).status.success(), "no junction");
}

#[test]
fn masks_subfolders_and_the_limit_are_entered_by_keys_alone() {
    let mut window = Window::new();
    let names = ["a.log", "b.log", "c.txt", "sub/d.log", "sub/e.log"];
    let folder = folder_with(&window, &names);
    window.act(vec![key_with(Key::O, CTRL_SHIFT)]);
    // Which files waits behind one line until it is changed.
    says(&mut window, "All files, at most 200");
    assert!(!window.text().contains("Leave out"), "it waits");
    enter(&mut window, &format!("\"{}\"", folder.display()));
    // Past Browse…, Also files in subfolders, then Change… gives the first
    // file field the keyboard.
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Space)]);
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Space)]);
    says(&mut window, "0 of 200 possible tabs are open");
    enter(&mut window, "*.log; *.evtx");
    enter(&mut window, "b*");
    enter(&mut window, "2");
    window.act(vec![key(Key::Space)]);
    assert_eq!(titles(&window), ["a.log", "d.log"]);
    assert_eq!(rows(&window.settle())[0].1, "a.log");
    says(
        &mut window,
        "1 more were not opened, because of the limit that you chose",
    );
    assert!(!window.text().contains("Most files"), "it closed");
}

#[test]
fn without_choices_the_files_of_the_folder_itself_open() {
    let mut window = Window::new();
    let folder = folder_with(&window, &["a.log", "b.txt", "sub/c.log"]);
    use_menu(&mut window, "File", "Open folder…");
    window.act(vec![Event::Text(folder.display().to_string())]);
    window.act(vec![key(Key::Enter)]);
    assert_eq!(titles(&window), ["a.log", "b.txt"]);
}

#[test]
fn a_wrong_choice_shows_its_reason_and_keeps_what_was_entered() {
    let mut window = Window::new();
    let folder = folder_with(&window, &["a.log"]);
    window.act(vec![key_with(Key::O, CTRL_SHIFT)]);
    window.act(vec![key(Key::Enter)]);
    says(&mut window, "Enter the path of a folder");
    enter(&mut window, &folder.display().to_string());
    // Past Browse… and the check box to Change….
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Space)]);
    enter(&mut window, r"sub\*.log");
    click_on(&mut window, "Open files", 0);
    says(&mut window, "a mask matches file names only");
    assert!(titles(&window).is_empty());
    // The first field has the keyboard again; past Browse… and the check
    // box are the fields of which files, shown for the check.
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Tab)]);
    enter(&mut window, "*.log");
    enter(&mut window, "");
    enter(&mut window, "0");
    click_on(&mut window, "Open files", 0);
    says(&mut window, "must be between 1 and");
    for _ in 0..5 {
        window.act(vec![key(Key::Tab)]);
    }
    enter(&mut window, "7");
    click_on(&mut window, "Open files", 0);
    assert_eq!(titles(&window), ["a.log"]);
    // What was entered is there the next time.
    window.act(vec![key_with(Key::O, CTRL_SHIFT)]);
    let text = window.text();
    assert!(text.contains("*.log") && text.contains('7'), "{text}");
    window.act(vec![key(Key::Escape)]);
    assert!(!window.text().contains("Open files"));
}

#[test]
fn a_path_that_is_no_folder_says_so_in_its_tab() {
    let mut window = Window::new();
    let file = window.log("a.log", b"text\n");
    window.act(vec![key_with(Key::O, CTRL_SHIFT)]);
    window.act(vec![Event::Text(file.display().to_string())]);
    window.act(vec![key(Key::Enter)]);
    says(&mut window, "is not a folder");
}

#[test]
fn every_skipped_entry_is_in_a_list_with_its_reason() {
    let mut window = Window::new();
    let folder = folder_with(&window, &["a.log"]);
    let target = window.folder.0.join("target");
    must(fs::create_dir(&target));
    let links: Vec<PathBuf> = (0..40)
        .map(|n| folder.join(format!("link{n:02}")))
        .collect();
    for link in &links {
        junction(link, &target);
    }
    window.main.open(&[folder]);
    window.settle();
    for link in &links {
        must(fs::remove_dir(link));
    }
    says(&mut window, "40 entries were skipped");
    click_on(&mut window, "Show skipped files", 0);
    says(&mut window, "40 left out of the folder opened last");
    let shown = |window: &mut Window| -> Vec<String> {
        let drawn = texts(&window.settle()).into_iter();
        let rows = drawn.filter(|(rect, text)| rect.min.y > 450.0 && text.contains("link"));
        rows.map(|(_, text)| text).collect()
    };
    let first = shown(&mut window);
    assert!(first.len() < 12, "only those in view: {}", first.len());
    assert!(first[0].contains("link00") && first[0].contains("not followed"));
    // The list has the keyboard, and goes to the last one.
    window.act(vec![key(Key::End)]);
    let last = shown(&mut window);
    assert!(
        last.last().is_some_and(|text| text.contains("link39")),
        "{last:?}"
    );
    window.act(vec![key(Key::Escape)]);
    assert!(!window.text().contains("left out of the folder"));
}
