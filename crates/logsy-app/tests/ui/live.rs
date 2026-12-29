//! Files that grow, rotate and disappear while they are on screen.

use std::fs::{self, OpenOptions};
use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{Key, Modifiers};
use logsy_app::{LinePosition, WorkbenchConfig};
use logsy_io::PollConfig;
use logsy_model::{ByteOffset, FileGeneration};

use crate::log_window::{Window, key, lines, rows, wheel};
use crate::support::{all_text, must};
use crate::tabs::click_on;

fn live(contents: &[u8]) -> Window {
    let (min, max) = (Duration::from_millis(10), Duration::from_millis(20));
    let mut window = Window::with_config(WorkbenchConfig {
        poll: must(PollConfig::new(min, max, 64)),
        ..WorkbenchConfig::default()
    });
    let path = window.log("app.log", contents);
    window.main.open(&[path]);
    window.settle();
    window
}

pub fn append(window: &Window, text: &[u8]) {
    crate::support::append(&window.folder.0.join("app.log"), text);
}

/// Draws until `expected` is on screen.
pub fn wait_for(window: &mut Window, expected: &str) {
    let started = Instant::now();
    loop {
        let text = all_text(&window.send(Vec::new()));
        if text.contains(expected) {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{expected:?} never appears in {text}"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn last(window: &mut Window) -> Option<(u64, String)> {
    rows(&window.settle()).pop()
}

#[test]
fn a_new_tab_follows_and_keeps_the_newest_line_in_view() {
    let mut window = live(&lines(500));
    assert_eq!(last(&mut window), Some((500, "line 500".to_owned())));
    assert!(window.text().contains("Following"));
    append(&window, b"line 501\nline 5");
    wait_for(&mut window, "line 501");
    assert_eq!(last(&mut window), Some((502, "line 5".to_owned())));
    append(&window, b"02\n");
    wait_for(&mut window, "line 502");
    assert_eq!(last(&mut window), Some((502, "line 502".to_owned())));
}

#[test]
fn scrolling_up_pauses_counts_new_lines_and_the_button_resumes() {
    let mut window = live(&lines(500));
    let paused = window.act(wheel(1.0, Modifiers::NONE));
    assert!(!window.text().contains("Following"));
    append(&window, b"a\nb\nc\n");
    wait_for(&mut window, "3 new lines");
    assert_eq!(rows(&window.settle()), paused, "the place is kept");
    click_on(&mut window, "3 new lines", 0);
    assert_eq!(last(&mut window), Some((503, "c".to_owned())));
    let text = window.text();
    assert!(text.contains("Following") && !text.contains("new line"));
}

#[test]
fn each_way_back_to_the_end_resumes() {
    let mut window = live(&lines(500));
    let is_following = |window: &mut Window| window.text().contains("Following");
    window.act(vec![key(Key::PageUp)]);
    assert!(!is_following(&mut window));
    window.act(vec![key(Key::End)]);
    assert!(is_following(&mut window));

    window.act(vec![key(Key::ArrowUp), key(Key::ArrowUp)]);
    window.act(vec![key(Key::ArrowDown)]);
    assert!(!is_following(&mut window), "one row is missing");
    window.act(vec![key(Key::ArrowDown)]);
    assert!(is_following(&mut window));
    window.act(wheel(-5.0, Modifiers::NONE));
    assert!(is_following(&mut window), "there is nothing below the end");

    window.act(vec![key(Key::Home)]);
    for _ in 0..30 {
        assert!(!is_following(&mut window) || last(&mut window).map(|row| row.0) == Some(500));
        window.act(vec![key(Key::PageDown)]);
    }
    assert!(
        is_following(&mut window),
        "a page that is cut off at the end"
    );

    click_on(&mut window, "Following", 0);
    assert!(!is_following(&mut window));
    click_on(&mut window, "Follow", 0);
    assert!(is_following(&mut window));
}

#[test]
fn a_file_that_fits_the_window_can_be_paused_by_moving_up() {
    let mut window = live(b"one\ntwo\n");
    assert!(window.text().contains("Following"));
    window.act(wheel(1.0, Modifiers::NONE));
    assert!(!window.text().contains("Following"));
    append(&window, b"three\n");
    wait_for(&mut window, "1 new line");
}

#[test]
fn a_rotated_file_is_shown_from_its_start_to_a_paused_reader() {
    let mut window = live(&lines(500));
    window.act(vec![key(Key::PageUp)]);
    let path = window.folder.0.join("app.log");
    must(fs::rename(&path, window.folder.0.join("app.log.1")));
    must(fs::write(&path, "new one\nnew two\n"));
    wait_for(&mut window, "rotated or replaced");
    wait_for(&mut window, "new two");
    assert!(window.text().contains("Your place was in the old one"));
    assert_eq!(
        rows(&window.settle()),
        [(1, "new one".to_owned()), (2, "new two".to_owned())]
    );
    assert!(window.text().contains("2 new lines"));
    // The notice is above the log, below the row of tabs, which has the new
    // lines with Follow.
    let drawn = crate::support::texts(&window.settle());
    let top = |wanted: &str| {
        let found = drawn.iter().find(|(_, text)| text.contains(wanted));
        found.map_or(f32::NAN, |(place, _)| place.min.y)
    };
    let (tab, new, notice, line) = (
        // "Changed: app.log".
        top("app.log"),
        top("2 new lines"),
        top("The file was rotated"),
        top("new two"),
    );
    assert!((tab - new).abs() < 2.0, "{tab} {new}");
    assert!(tab < notice && notice < line, "{tab} {notice} {line}");
    click_on(&mut window, "Dismiss", 0);
    assert!(!window.text().contains("rotated"));
}

#[test]
fn a_truncated_file_is_followed_on() {
    let mut window = live(&lines(500));
    must(
        OpenOptions::new()
            .write(true)
            .open(window.folder.0.join("app.log"))
            .and_then(|file| file.set_len(0)),
    );
    wait_for(&mut window, "truncated");
    append(&window, b"fresh\n");
    wait_for(&mut window, "fresh");
    assert_eq!(rows(&window.settle()), [(1, "fresh".to_owned())]);
    assert!(window.text().contains("Following"));
}

#[test]
fn a_missing_file_says_so_and_keeps_what_was_read() {
    let mut window = live(b"one\ntwo\n");
    let path = window.folder.0.join("app.log");
    let hidden = window.folder.0.join("hidden");
    must(fs::rename(&path, &hidden));
    wait_for(&mut window, "no file at this path");
    assert_eq!(rows(&window.settle()).len(), 2);
    must(fs::rename(&hidden, &path));
    let started = Instant::now();
    while window.text().contains("no file at this path") {
        assert!(started.elapsed() < Duration::from_secs(10), "never back");
    }
}

#[test]
fn a_rotation_reaches_every_part_of_the_window_together() {
    let mut window = live(&lines(500));
    window.act(vec![key(Key::PageUp)]);
    let session = window.main.workbench_mut().session_mut();
    let source = session.sources()[0].id();
    let marked = LinePosition {
        source,
        generation: FileGeneration::FIRST,
        line: 1,
        offset: ByteOffset::new(0),
    };
    must(session.bookmarks_mut().toggle(marked));
    let path = window.folder.0.join("app.log");
    must(fs::rename(&path, window.folder.0.join("app.log.1")));
    must(fs::write(&path, "new\n"));
    let started = Instant::now();
    loop {
        window.send(Vec::new());
        let workbench = window.main.workbench_mut();
        let source = workbench.session().sources()[0].clone();
        let is_stale = workbench.session().bookmarks().iter().all(|one| one.stale);
        let Some(view) = workbench.view() else {
            continue;
        };
        let in_source = source.file().map(|file| file.generation);
        let generation = view.now.index.generation();
        assert_eq!(in_source, Some(generation));
        assert_eq!(view.rows.generation(), generation);
        assert_eq!(view.follow.generation(), generation);
        assert_eq!(is_stale, generation.get() == 1);
        if generation.get() == 1 {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "never rotates");
    }
}

#[test]
fn a_file_that_grows_in_a_hidden_tab_is_up_to_date_when_it_is_shown() {
    let mut window = live(&lines(500));
    let other = window.log("other.log", b"other");
    window.main.open(&[&other as &Path]);
    window.settle();
    append(&window, b"unseen\n");
    std::thread::sleep(Duration::from_millis(100));
    click_on(&mut window, "app.log", 0);
    wait_for(&mut window, "unseen");
    assert_eq!(last(&mut window).map(|row| row.0), Some(501));
}

/// Follow is as wide whether it follows or not, so the row does not move
/// under the pointer (UI polish P12).
#[test]
fn follow_keeps_its_width_so_the_row_does_not_move() {
    let mut window = live(&lines(500));
    let highlights = |window: &mut Window| {
        crate::support::texts(&window.settle())
            .into_iter()
            .find(|(_, text)| text == "Highlights")
            .expect("Highlights")
            .0
    };
    assert!(window.text().contains("Following"));
    let following = highlights(&mut window);
    window.act(wheel(1.0, Modifiers::NONE));
    assert!(!window.text().contains("Following"));
    assert_eq!(highlights(&mut window), following);
}
