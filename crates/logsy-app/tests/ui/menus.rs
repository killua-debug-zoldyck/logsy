//! The menu bar (UI redesign phase 3): every command is in its menu with its
//! keys, does there what its keys do, and says why it cannot run when it
//! cannot. File ▸ Exit and Ctrl + Q close the window as its close button does.

use eframe::egui::accesskit::Role;
use eframe::egui::{
    Event, FullOutput, Key, KeyboardShortcut, Modifiers, Pos2, Rect, ViewportCommand,
    ViewportEvent, ViewportId, vec2,
};
use logsy_app::ui::{COMMANDS, Keys, sizes};

use crate::accessible::{Tree, name};
use crate::log_window::{Window, key, key_with, lines};
use crate::support::{frame, input, texts};
use crate::tabs::{click_on, use_menu};

const CTRL: Modifiers = Modifiers::CTRL;

/// Two logs, the second shown with all of it selected and a bookmark, and a
/// tab that was closed: most commands can run.
fn ready() -> Window {
    let mut window = Window::showing(&lines(500));
    let third = window.log("third.log", b"x\n");
    window.main.open(&[third]);
    window.act(vec![key_with(Key::W, CTRL)]);
    let other = window.log("other.log", &lines(50));
    window.main.open(&[other]);
    window.settle();
    window.act(vec![key(Key::Home)]);
    window.act(vec![key_with(Key::ArrowDown, CTRL)]);
    window.act(vec![key_with(Key::F2, CTRL)]);
    window.act(vec![key_with(Key::A, CTRL)]);
    window.ctx.enable_accesskit();
    window.settle();
    window
}

/// What the user can tell of the window: what it shows, its dialogs, what
/// has the keyboard and which tab is shown.
fn seen(window: &mut Window) -> String {
    let output = window.settle();
    let tree = Tree::of(&output);
    let dialogs: Vec<_> = tree.all(Role::Dialog).into_iter().map(name).collect();
    let session = window.main.workbench().session();
    let shown = session
        .active()
        .and_then(|tab| session.tab(tab))
        .map(|tab| tab.id());
    // Each window has a folder of its own.
    let folder = window.folder.0.display().to_string();
    let drawn = texts(&output)
        .into_iter()
        .map(|(_, text)| text.replace(&folder, "…"));
    let drawn: Vec<_> = drawn.collect();
    format!(
        "{dialogs:?} {:?} {} tabs, {shown:?}, {} bookmarks\n{}",
        tree.focus(),
        session.tabs().len(),
        session.bookmarks().len(),
        drawn.join("\n")
    )
}

/// The event that a key gives egui.
fn pressed(shortcut: KeyboardShortcut) -> Event {
    // egui turns Ctrl + C into a copy.
    if shortcut == KeyboardShortcut::new(CTRL, Key::C) {
        return Event::Copy;
    }
    // On Windows, egui is told of Ctrl as the command key too.
    let mut modifiers = shortcut.modifiers;
    modifiers.command = modifiers.ctrl;
    key_with(shortcut.logical_key, modifiers)
}

#[test]
fn every_command_is_in_its_menu_and_does_what_its_keys_do() {
    let before = seen(&mut ready());
    for command in &COMMANDS {
        if command.label == "Exit" {
            // It closes the window; see the tests below.
            continue;
        }
        let mut by_menu = ready();
        use_menu(&mut by_menu, command.menu.title(), command.label);
        by_menu.send(vec![Event::PointerGone]);
        let chosen = seen(&mut by_menu);
        // They need the timeline or the Events chart shown, as moment.rs
        // and frequency.rs test; the user guide opens outside the window, as
        // user_guide.rs tests.
        let needs_more = [
            "Same moment in other files",
            "Hide the Events chart",
            "User guide…",
        ];
        if !needs_more.contains(&command.label) {
            assert_ne!(chosen, before, "{} does nothing", command.label);
        }
        let shortcut = match command.keys {
            Keys::Window(shortcut) | Keys::Log(shortcut) => shortcut,
            Keys::None => continue,
        };
        let mut by_keys = ready();
        by_keys.act(vec![pressed(shortcut)]);
        assert_eq!(
            chosen,
            seen(&mut by_keys),
            "{} differs from its keys",
            command.label
        );
    }
}

#[test]
fn a_command_that_cannot_run_is_dimmed_and_says_why() {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    let mut dimmed = Vec::new();
    for title in [
        "File",
        "Edit",
        "View",
        "Search",
        "Analyze",
        "Bookmarks",
        "Help",
    ] {
        click_on(&mut window, title, 0);
        let tree = Tree::of(&window.settle());
        for item in tree.all(Role::MenuItem) {
            if item.is_disabled() {
                let why = item.description().unwrap_or_default().to_owned();
                dimmed.push((name(item), why));
            }
        }
        window.act(vec![key(Key::Escape)]);
    }
    let said = |label: &str| {
        dimmed
            .iter()
            .find(|(one, _)| one == label)
            .map(|(_, why)| why)
    };
    assert_eq!(said("Copy").map(String::as_str), Some("Show a log first."));
    assert_eq!(said("Find…").map(String::as_str), Some("Show a log first."));
    assert_eq!(
        said("Timeline").map(String::as_str),
        Some("Open a file first.")
    );
    assert_eq!(
        said("Close tab").map(String::as_str),
        Some("No tab is open.")
    );
    assert_eq!(
        said("Export evidence…").map(String::as_str),
        Some("Set a bookmark first.")
    );
    for (label, why) in &dimmed {
        assert!(!why.is_empty(), "{label} says not why");
    }
    for label in ["Open file…", "Open folder…", "Exit", "Reader settings…"] {
        assert!(said(label).is_none(), "{label} is dimmed with nothing open");
    }
    // A dimmed item does nothing when it is clicked.
    click_on(&mut window, "Analyze", 0);
    click_on(&mut window, "Timeline", 0);
    assert!(window.main.workbench().session().tabs().is_empty());
}

/// Draws frames until nothing changes, with what the window asked of the
/// system on the way.
pub fn commands_while(window: &mut Window, events: Vec<Event>) -> Vec<ViewportCommand> {
    let mut asked = commands(&window.send(events));
    for _ in 0..10 {
        asked.extend(commands(&window.send(Vec::new())));
    }
    asked
}

fn commands(output: &FullOutput) -> Vec<ViewportCommand> {
    let root = output.viewport_output.get(&ViewportId::ROOT);
    root.map(|viewport| viewport.commands.clone())
        .unwrap_or_default()
}

#[test]
fn exit_and_ctrl_q_close_the_window() {
    let mut window = Window::showing(b"one\n");
    let asked = commands_while(&mut window, vec![key_with(Key::Q, CTRL)]);
    assert!(asked.contains(&ViewportCommand::Close), "{asked:?}");
    click_on(&mut window, "File", 0);
    let at = texts(&window.settle())
        .into_iter()
        .find(|(_, text)| text == "Exit")
        .map(|(place, _)| place.center());
    let Some(at) = at else { panic!("no Exit") };
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![crate::log_window::press(at, true)]);
    let asked = commands_while(&mut window, vec![crate::log_window::press(at, false)]);
    assert!(asked.contains(&ViewportCommand::Close), "{asked:?}");
}

/// A frame in which the system asks the window to close, as after Close.
pub fn asked_to_close(window: &mut Window) -> Vec<ViewportCommand> {
    let mut raw = input(Vec::new());
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, window.size));
    let root = raw.viewports.entry(ViewportId::ROOT).or_default();
    root.events.push(ViewportEvent::Close);
    let main = &mut window.main;
    let output = frame(&window.ctx, raw, |ui| main.draw(ui));
    let mut asked = commands(&output);
    asked.extend(commands_while(window, Vec::new()));
    asked
}

#[test]
fn ctrl_q_with_unsaved_notes_asks_first() {
    let mut window = Window::showing(b"one\ntwo\n");
    for keys in [Key::ArrowDown, Key::F2, Key::B] {
        window.act(vec![key_with(keys, CTRL)]);
    }
    window.act(vec![key(Key::Home)]);
    click_on(&mut window, "Edit note", 0);
    window.act(vec![Event::Paste("why".into())]);
    click_on(&mut window, "Apply note", 0);
    let asked = commands_while(&mut window, vec![key_with(Key::Q, CTRL)]);
    assert!(asked.contains(&ViewportCommand::Close));
    let asked = asked_to_close(&mut window);
    assert!(asked.contains(&ViewportCommand::CancelClose), "{asked:?}");
    assert!(
        window
            .text()
            .contains("Bookmark notes have unsaved changes")
    );
    click_on(&mut window, "Discard and close", 0);
    // Once discarded, closing is not stopped again.
    let asked = asked_to_close(&mut window);
    assert!(!asked.contains(&ViewportCommand::CancelClose), "{asked:?}");
}

#[test]
fn the_open_dialog_opens_a_path_on_enter_and_nothing_on_escape() {
    let mut window = Window::new();
    let log = window.log("typed.log", b"typed\n");
    window.ctx.enable_accesskit();
    use_menu(&mut window, "File", "Open file…");
    let tree = Tree::of(&window.settle());
    assert_eq!(name(tree.one(Role::Dialog)), "Open a file or folder");
    let typed = log.display().to_string();
    window.act(vec![Event::Text(typed.clone())]);
    window.act(vec![key(Key::Escape)]);
    assert!(Tree::of(&window.settle()).all(Role::Dialog).is_empty());
    assert!(window.main.workbench().session().tabs().is_empty());
    // Again, with what was typed kept, and Enter.
    window.act(vec![key_with(Key::O, CTRL)]);
    window.act(vec![key(Key::Enter)]);
    assert!(Tree::of(&window.settle()).all(Role::Dialog).is_empty());
    let titles: Vec<_> = window.main.workbench().session().tab_titles();
    assert_eq!(titles.len(), 1);
    assert_eq!(titles[0].1, "typed.log");
}

#[test]
fn the_open_dialog_opens_folders_and_says_what_cannot_be_opened() {
    let mut window = Window::new();
    let folder = window.folder.0.join("logs");
    crate::support::must(std::fs::create_dir(&folder));
    crate::support::must(std::fs::write(folder.join("a.log"), b"a\n"));
    window.act(vec![key_with(Key::O, CTRL)]);
    window.act(vec![Event::Text(folder.display().to_string())]);
    window.act(vec![key(Key::Enter)]);
    let titles: Vec<_> = window.main.workbench().session().tab_titles();
    assert!(
        titles.iter().any(|(_, title)| title == "a.log"),
        "{titles:?}"
    );
    let missing = window.folder.0.join("nothing here.log");
    window.act(vec![key_with(Key::O, CTRL)]);
    window.act(vec![Event::Text(missing.display().to_string())]);
    window.act(vec![key(Key::Enter)]);
    let text = window.text();
    assert!(text.contains("nothing here.log"), "{text}");
}

#[test]
fn the_row_of_tabs_holds_the_tabs_and_the_logs_controls() {
    let mut window = Window::showing(b"one\n");
    window.ctx.enable_accesskit();
    let output = window.settle();
    let drawn = texts(&output);
    let row = |text: &str| {
        let found = drawn.iter().find(|(_, shown)| shown == text);
        found.map(|(place, _)| place.center().y)
    };
    let tab = row("app.log");
    assert!(tab.is_some());
    for control in ["Follow", "Highlights", "Reader settings"] {
        let at = row(control);
        assert!(
            at.is_some_and(|y| Some((y - tab.unwrap_or(0.0)).abs()) < Some(2.0)),
            "{control}"
        );
    }
    let tree = Tree::of(&output);
    let tips: Vec<_> = tree.all(Role::Button).into_iter().map(name).collect();
    assert!(tips.contains(&"Highlights".to_owned()));
    // Below the menu bar.
    let file = row("File");
    assert!(file.is_some_and(|y| tab.is_some_and(|tab| y < tab)));
}

#[test]
fn in_the_smallest_window_an_open_menu_is_in_view() {
    let mut window = Window::showing(&lines(1_000));
    window.ctx.enable_accesskit();
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    window.settle();
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    for menu in ["File", "Help"] {
        window.act(vec![key(Key::F10)]);
        for _ in 0..7 {
            let tree = Tree::of(&window.settle());
            if tree.focus() == (Role::MenuItem, menu.to_owned()) {
                break;
            }
            window.send(vec![key(Key::ArrowLeft)]);
        }
        window.act(vec![key(Key::ArrowDown)]);
        let output = window.settle();
        let tree = Tree::of(&output);
        let (role, focused) = tree.focus();
        assert_eq!(role, Role::MenuItem, "{menu}: {focused}");
        let Some(bounds) = tree.focus_bounds() else {
            panic!("{focused} is not drawn");
        };
        assert!(screen.contains_rect(bounds), "{focused} at {bounds:?}");
        window.act(vec![key(Key::Escape)]);
    }
}

#[test]
fn in_the_smallest_window_the_row_of_tabs_keeps_the_logs_controls() {
    let mut window = Window::showing(&lines(1_000));
    for index in 0..6 {
        let more = window.log(&format!("more-{index}.log"), b"more\n");
        window.main.open(&[more]);
    }
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    window.ctx.enable_accesskit();
    let output = window.settle();
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    let drawn = texts(&output);
    // The shown tab is the last one opened, which follows its file.
    for text in [
        "File",
        "Following",
        "Highlights",
        "Reader settings",
        "read-only",
    ] {
        let place = drawn.iter().find(|(_, shown)| shown == text);
        let Some((place, _)) = place else {
            panic!("{text} is not drawn");
        };
        assert!(screen.contains_rect(*place), "{text} at {place:?}");
    }
    // The log keeps a row.
    let tree = Tree::of(&output);
    let log = tree
        .all(Role::ListBox)
        .into_iter()
        .find(|node| name(node).starts_with("Log "))
        .and_then(|node| node.bounds());
    let Some(log) = log else { panic!("no log") };
    assert!(log.y1 - log.y0 >= f64::from(sizes::LOG_TEXT), "{log:?}");
}

/// Each menu is in groups with a line between them (UI polish P47), and
/// Sources sidebar says whether it is on, to screen readers too.
#[test]
fn menus_are_grouped_and_sources_sidebar_is_checked_while_shown() {
    let mut window = ready();
    click_on(&mut window, "File", 0);
    let shown = texts(&window.settle());
    let top = |label: &str| {
        shown
            .iter()
            .find(|(_, text)| text == label)
            .unwrap_or_else(|| panic!("no {label}"))
            .0
            .min
            .y
    };
    let in_group = top("Open folder…") - top("Open file…");
    let across = top("Close tab") - top("Save as new workspace…");
    assert!(
        across > in_group,
        "{across} after a group, {in_group} within"
    );
    window.act(vec![key(Key::Escape)]);
    let checked = |window: &mut Window| {
        click_on(window, "View", 0);
        let output = window.settle();
        let tree = Tree::of(&output);
        let item = tree
            .all(Role::MenuItemCheckBox)
            .into_iter()
            .find(|node| name(node) == "Sources sidebar")
            .map(|node| node.toggled());
        window.act(vec![key(Key::Escape)]);
        item
    };
    use eframe::egui::accesskit::Toggled;
    // The test window starts with the sidebar closed (`log_window.rs`).
    assert_eq!(checked(&mut window), Some(Some(Toggled::False)));
    window.act(vec![key_with(Key::E, Modifiers::CTRL | Modifiers::SHIFT)]);
    assert_eq!(checked(&mut window), Some(Some(Toggled::True)));
}

/// The titles have Windows' room between them in a wide window, and all of
/// them fit the narrowest one (owner: "way too tight").
#[test]
fn the_titles_have_room_in_a_wide_window_and_fit_a_narrow_one() {
    let mut window = Window::showing(&lines(10));
    let gap_and_end = |window: &mut Window| {
        let drawn = texts(&window.settle());
        let at = |name: &str| {
            let found = drawn
                .iter()
                .find(|(rect, text)| text == name && rect.min.y < 30.0);
            found
                .map(|(rect, _)| *rect)
                .unwrap_or_else(|| panic!("no {name:?}"))
        };
        (at("Edit").min.x - at("File").max.x, at("Help").max.x)
    };
    window.size = vec2(1440.0, 900.0);
    let (gap, _) = gap_and_end(&mut window);
    assert!(gap >= 2.0 * sizes::GAP, "{gap}");
    window.size = vec2(480.0, 320.0);
    let (narrow, end) = gap_and_end(&mut window);
    assert!(narrow < gap, "{narrow}");
    assert!(end <= 480.0, "{end}");
}
