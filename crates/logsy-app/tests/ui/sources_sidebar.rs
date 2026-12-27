//! The sources sidebar: one label per source that says how it is read, the
//! drawer opened by Enter or a click, and its room in a small window (UI
//! redesign phase 5).

use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers, Pos2, Rect, vec2};
use logsy_app::ui::sizes;
use logsy_parser::BuiltinProfile;

use crate::accessible::{Tree, name};
use crate::log_window::{Window, key, key_with};
use crate::setup_support::{drawer_heading, sidebar_entry, web_log};
use crate::timeline_room::walk_to;
use crate::timeline_support::{choice, choose, open};

/// The names of the sidebar's entries, as a screen reader says them.
fn entries(window: &mut Window) -> Vec<String> {
    let tree = Tree::of(&window.settle());
    let buttons = tree.all(Role::Button);
    buttons
        .into_iter()
        .map(name)
        .filter(|name| name.ends_with("Set up how it is read"))
        .collect()
}

/// Waits until no entry is still looking at its file.
fn looked_at(window: &mut Window) -> Vec<String> {
    let started = std::time::Instant::now();
    loop {
        let entries = entries(window);
        if entries
            .iter()
            .all(|entry| !entry.contains("Looking at the file"))
        {
            return entries;
        }
        assert!(started.elapsed().as_secs() < 10, "{entries:?}");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn each_source_says_in_one_label_how_it_is_read() {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    open(&mut window, "utc.log", &web_log(20, "Z"));
    open(&mut window, "local.log", &web_log(20, ""));
    open(&mut window, "noise.log", b"alpha\nbeta\n");
    let json = open(
        &mut window,
        "json.log",
        &crate::timeline_support::json_log(5),
    );
    choose(&mut window, json, choice(BuiltinProfile::JsonLines));
    let missing = window.folder.0.join("missing.log");
    window.main.open(&[missing]);
    window.open_sidebar();
    let entries = looked_at(&mut window);
    let of = |file: &str| {
        let entry = entries
            .iter()
            .find(|entry| entry.starts_with(&format!("{file},")));
        entry
            .cloned()
            .unwrap_or_else(|| panic!("{file} is not in {entries:?}"))
    };
    assert!(
        of("utc.log").ends_with(", Set up. Set up how it is read"),
        "{entries:?}"
    );
    assert!(of("utc.log").contains("20 lines"), "{entries:?}");
    assert!(
        of("local.log").contains(", Needs a time zone."),
        "{entries:?}"
    );
    assert!(of("noise.log").contains(", Text only."), "{entries:?}");
    assert!(of("json.log").contains(", JSON Lines."), "{entries:?}");
    assert!(
        of("missing.log").contains(", Cannot be read: "),
        "{entries:?}"
    );
}

#[test]
fn enter_on_a_source_opens_its_drawer_and_the_key_closes_the_sidebar() {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    open(&mut window, "utc.log", &web_log(20, "Z"));
    window.open_sidebar();
    let entry = |name: &str| name.starts_with("utc.log,") && name.ends_with("how it is read");
    let mut name = String::new();
    for _ in 0..60 {
        name = entries(&mut window).into_iter().next().unwrap_or_default();
        if !name.contains("Looking") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(entry(&name), "{name}");
    walk_to(&mut window, key(Key::Tab), &name, |_| true);
    window.act(vec![key(Key::Enter)]);
    crate::live::wait_for(&mut window, &drawer_heading("utc.log"));
    // The sidebar closes with its key, and the drawer stays.
    window.act(vec![key_with(Key::E, Modifiers::CTRL | Modifiers::SHIFT)]);
    assert!(sidebar_entry(&mut window, "utc.log").is_none());
    crate::live::wait_for(&mut window, &drawer_heading("utc.log"));
}

#[test]
fn in_the_smallest_window_the_sidebar_collapses_and_the_log_keeps_its_rows() {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    open(&mut window, "utc.log", &web_log(200, "Z"));
    window.open_sidebar();
    assert!(
        sidebar_entry(&mut window, "utc.log").is_some(),
        "drawn when wide"
    );
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    let output = window.settle();
    assert!(
        sidebar_entry(&mut window, "utc.log").is_none(),
        "collapsed when narrow"
    );
    let tree = Tree::of(&output);
    let log = tree
        .all(Role::ListBox)
        .into_iter()
        .find(|node| name(node).starts_with("Log "))
        .and_then(|node| node.bounds());
    let Some(log) = log else {
        panic!("the log is not drawn");
    };
    let log = Rect::from_min_max(
        Pos2::new(log.x0 as f32, log.y0 as f32),
        Pos2::new(log.x1 as f32, log.y1 as f32),
    );
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    assert!(
        log.height() >= sizes::LOG_TEXT && screen.contains_rect(log),
        "the log has {log:?}"
    );
    assert!(log.min.x < 1.0, "the log starts at the left edge: {log:?}");
}
