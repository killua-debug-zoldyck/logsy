//! The Windows pickers behind Browse…: what each dialog asks for, and what
//! it does with the answer. The test answers as the user would, so the
//! flow is tested without Windows' own dialog, which `logsy-platform` shows.

use eframe::egui::Modifiers;
use eframe::egui::accesskit::Role;
use logsy_app::ui::{answer_pick, take_pick};
use logsy_platform::PickKind;

use crate::accessible::{spoken, tree};
use crate::log_window::{Window, key_with};
use crate::tabs::{click_named, click_on};

fn ctrl() -> Modifiers {
    Modifiers::CTRL
}

/// The picker that the last frame asked for, as the window would show it.
fn asked(window: &mut Window) -> logsy_platform::PickRequest {
    window.settle();
    take_pick(&window.ctx).unwrap_or_else(|| panic!("no picker was asked for"))
}

/// The user's answer, and the frames after it.
fn answer(window: &mut Window, path: Option<std::path::PathBuf>) {
    answer_pick(&window.ctx, path);
    window.settle();
    window.settle();
}

#[test]
fn a_file_picked_for_open_file_opens_at_once() {
    let mut window = Window::new();
    let log = window.log("picked.log", b"one\ntwo\n");
    window.act(vec![key_with(eframe::egui::Key::O, ctrl())]);
    click_named(&mut window, "Browse for a file to open");
    let request = asked(&mut window);
    assert_eq!(request.kind, PickKind::File);
    // One picker at a time: Browse… again asks for nothing more.
    assert!(take_pick(&window.ctx).is_none());
    answer(&mut window, Some(log));
    let session = window.main.workbench().session();
    assert_eq!(session.tabs().len(), 1, "the file did not open");
    assert!(
        !window.text().contains("Open a file or folder"),
        "it stays open"
    );
}

#[test]
fn a_cancelled_picker_changes_nothing_and_browse_has_the_keyboard() {
    let mut window = spoken(Window::new());
    window.act(vec![key_with(eframe::egui::Key::O, ctrl())]);
    click_named(&mut window, "Browse for a file to open");
    asked(&mut window);
    answer(&mut window, None);
    assert!(window.text().contains("Open a file or folder"));
    assert!(window.main.workbench().session().tabs().is_empty());
    assert_eq!(
        tree(&mut window).focus(),
        (Role::Button, "Browse for a file to open".to_owned())
    );
}

#[test]
fn a_long_folder_path_is_put_in_the_field_whole_and_takes_the_keyboard() {
    let mut window = spoken(Window::new());
    window.act(vec![key_with(
        eframe::egui::Key::O,
        ctrl().plus(Modifiers::SHIFT),
    )]);
    click_named(&mut window, "Browse for a folder");
    let request = asked(&mut window);
    assert_eq!(request.kind, PickKind::Folder);
    // Longer than the old 260 characters of Windows paths.
    let long = format!(r"\\?\C:\{}", ["logs"; 70].join(r"\"));
    answer(&mut window, Some(long.clone().into()));
    let focus = tree(&mut window).focus();
    assert_eq!(focus.0, Role::TextInput);
    let text = window.text();
    assert!(text.contains(&long[..60]), "{text}");
}

#[test]
fn save_as_new_workspace_picks_a_new_logsy_file_and_saves_to_it() {
    let mut window = Window::showing(b"one\ntwo\n");
    let path = window.folder.0.join("picked.logsy");
    window.act(vec![key_with(
        eframe::egui::Key::S,
        ctrl().plus(Modifiers::SHIFT),
    )]);
    click_named(&mut window, "Browse for a new workspace file");
    let request = asked(&mut window);
    assert_eq!(
        request.kind,
        PickKind::NewFile {
            kind_name: "Logsy workspace".to_owned(),
            extension: "logsy".to_owned(),
        }
    );
    answer(&mut window, Some(path.clone()));
    let started = std::time::Instant::now();
    while window.main.workbench().workspace_busy() {
        window.send(Vec::new());
        assert!(started.elapsed().as_secs() < 10, "never saved");
    }
    window.settle();
    assert!(path.exists(), "nothing was saved to {}", path.display());
    assert!(
        !window.text().contains("Keeps the open files"),
        "it stays open"
    );
}

#[test]
fn the_picker_starts_from_what_was_typed() {
    let mut window = Window::new();
    let typed = window.folder.0.join("some.log");
    window.act(vec![key_with(eframe::egui::Key::O, ctrl())]);
    window.act(vec![eframe::egui::Event::Text(typed.display().to_string())]);
    click_on(&mut window, "Browse…", 0);
    let request = asked(&mut window);
    assert_eq!(request.start, Some(typed));
}
