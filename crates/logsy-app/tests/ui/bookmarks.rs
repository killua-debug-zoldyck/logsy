//! Bookmarks on screen: setting them, their signs, and their list.

use std::fs;

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, FullOutput, Key, Modifiers, Pos2, Rect, Shape, pos2, vec2};
use logsy_app::ui::{NEUTRAL_VIOLET, sizes};
use logsy_app::{BookmarkLimit, Bookmarks};

use crate::accessible::{Tree, name};
use crate::live::wait_for;
use crate::log_window::{Window, key, key_with, lines, press, rows, wheel};
use crate::support::{must, rotate, texts};
use crate::tabs::click_on;

const CTRL: Modifiers = Modifiers::CTRL;
const SHIFT: Modifiers = Modifiers::SHIFT;

/// The heights at which the sign of a bookmark is drawn.
fn signs(output: &FullOutput) -> Vec<f32> {
    let shapes = output.shapes.iter();
    let halves = shapes.filter_map(|clipped| match &clipped.shape {
        Shape::Path(path) if path.fill == NEUTRAL_VIOLET.accent => {
            let bounds = Rect::from_points(&path.points);
            (bounds.max.x < 20.0 && clipped.clip_rect.contains(bounds.center()))
                .then(|| bounds.center().y)
        }
        _ => None,
    });
    let mut heights: Vec<f32> = halves.collect();
    heights.sort_by(f32::total_cmp);
    heights.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    heights
}

/// The numbers of the lines in view that have a sign.
fn signed(window: &mut Window) -> Vec<u64> {
    let output = window.settle();
    let signs = signs(&output);
    let numbers = texts(&output).into_iter().filter_map(|(rect, text)| {
        let is_number = rect.min.x < 100.0 && rect.max.y < list_top(&output);
        let number = text.parse::<u64>().ok().filter(|_| is_number)?;
        let has_sign = signs.iter().any(|y| (y - rect.center().y).abs() < 4.0);
        has_sign.then_some(number)
    });
    numbers.collect()
}

/// Where the panel with the list begins.
fn list_top(output: &FullOutput) -> f32 {
    let drawn = texts(output);
    let heading = drawn
        .iter()
        .filter(|(rect, text)| text == "Bookmarks" && rect.min.y > 100.0);
    heading.map(|(rect, _)| rect.min.y).fold(700.0, f32::min)
}

/// Where the number of `line` is.
fn number_of(window: &mut Window, line: u64) -> Pos2 {
    let drawn = texts(&window.settle());
    let number = drawn
        .iter()
        .find(|(rect, text)| rect.min.x < 100.0 && *text == line.to_string());
    match number {
        Some((rect, _)) => rect.center(),
        None => panic!("line {line} is not in view"),
    }
}

fn click(window: &mut Window, at: Pos2) {
    window.act(vec![Event::PointerMoved(at)]);
    window.act(vec![press(at, true)]);
    window.act(vec![press(at, false)]);
}

fn click_number(window: &mut Window, line: u64) {
    let at = number_of(window, line);
    click(window, at);
}

/// The bookmarked lines.
fn bookmarked(window: &Window) -> Vec<u64> {
    let listed = window.main.workbench().listed_bookmarks();
    listed.iter().map(|one| one.bookmark.line).collect()
}

/// The texts of the list, below its heading, without the log.
fn list(window: &mut Window) -> Vec<String> {
    let output = window.settle();
    let top = list_top(&output);
    let drawn = texts(&output).into_iter();
    drawn
        .filter(|(rect, _)| rect.min.y > top + 5.0 && rect.max.y < 675.0)
        .map(|(_, text)| text)
        .collect()
}

/// The line of the marked place, if it is in view.
fn place(window: &mut Window) -> Option<u64> {
    let shown = rows(&window.settle());
    let view = window.main.workbench_mut().view()?;
    let caret = view.selection()?.active();
    let text = view.rows.row_with(caret)?.text().to_owned();
    shown.iter().find(|row| row.1 == text).map(|row| row.0)
}

fn says(window: &mut Window, expected: &str) {
    let text = window.text();
    assert!(text.contains(expected), "{expected:?} is not in {text}");
}

#[test]
fn a_click_on_a_number_sets_a_bookmark_and_selects_nothing() {
    let mut window = Window::showing(&lines(1_000));
    click_number(&mut window, 5);
    click_number(&mut window, 9);
    assert_eq!(signed(&mut window), [5, 9]);
    assert_eq!(bookmarked(&window), [5, 9]);
    let view = window.main.workbench_mut().view();
    assert!(view.is_some_and(|view| view.selection().is_none()));
    click_number(&mut window, 5);
    assert_eq!(signed(&mut window), [9]);
}

#[test]
fn the_wheel_still_scrolls_over_the_numbers() {
    let mut window = Window::showing(&lines(1_000));
    let at = number_of(&mut window, 5);
    let mut events = wheel(-1.0, Modifiers::NONE);
    events[0] = Event::PointerMoved(at);
    assert_eq!(window.act(events)[0].0, 4);
}

#[test]
fn ctrl_f2_acts_on_the_marked_line() {
    let mut window = Window::showing(&lines(1_000));
    window.act(vec![key_with(Key::F2, CTRL)]);
    assert!(bookmarked(&window).is_empty());
    says(&mut window, "Mark a line first");
    window.act(vec![key_with(Key::ArrowDown, CTRL)]);
    assert!(!window.text().contains("Mark a line first"), "it is over");
    window.act(vec![key_with(Key::F2, CTRL)]);
    assert_eq!(bookmarked(&window), [2]);
    assert_eq!(signed(&mut window), [2]);
    window.act(vec![key_with(Key::F2, CTRL)]);
    assert!(signed(&mut window).is_empty());
}

#[test]
fn f2_goes_from_bookmark_to_bookmark() {
    let mut window = Window::showing(&lines(1_000));
    window.act(vec![key(Key::F2)]);
    says(&mut window, "no bookmark");
    for line in [3, 8] {
        click_number(&mut window, line);
    }
    window.act(vec![key(Key::End)]);
    click_number(&mut window, 990);
    window.act(vec![key(Key::Home)]);
    for expected in [3, 8, 990] {
        window.act(vec![key(Key::F2)]);
        assert_eq!(place(&mut window), Some(expected));
    }
    window.act(vec![key(Key::F2)]);
    assert_eq!(place(&mut window), Some(3));
    says(&mut window, "this is the first one");
    window.act(vec![key_with(Key::F2, SHIFT)]);
    assert_eq!(place(&mut window), Some(990));
    says(&mut window, "this is the last one");
    window.act(vec![key_with(Key::F2, SHIFT)]);
    assert_eq!(place(&mut window), Some(8));
}

/// Two logs, each with a bookmark; the second one is shown, with the list.
fn two_files() -> Window {
    let mut window = Window::showing(&lines(1_000));
    click_number(&mut window, 4);
    let other = window.log("other.log", &lines(500));
    window.main.open(&[other]);
    window.settle();
    window.act(vec![key(Key::Home)]);
    click_number(&mut window, 7);
    window.act(vec![key_with(Key::B, CTRL)]);
    window
}

#[test]
fn the_list_has_the_bookmarks_of_every_open_file() {
    let mut window = two_files();
    assert_eq!(signed(&mut window), [7], "not that of the other file");
    let expected = [
        "Export evidence…",
        "Edit note",
        "Remove",
        "2 bookmarks in 2 files, 2 current",
        "4",
        "app.log",
        "line 4",
        "7",
        "other.log",
        "line 7",
    ];
    let mut listed = list(&mut window);
    let mut expected: Vec<String> = expected.map(str::to_owned).to_vec();
    listed.sort();
    expected.sort();
    assert_eq!(listed, expected);
    // Asked for again, it stays.
    window.act(vec![key_with(Key::B, CTRL)]);
    assert_eq!(list(&mut window).len(), expected.len(), "it stays");
}

#[test]
fn a_click_and_enter_go_to_the_line_in_its_tab() {
    let mut window = two_files();
    let active = |window: &Window| {
        let session = window.main.workbench().session();
        let tab = session.active().and_then(|tab| session.tab(tab)?.source());
        let source = tab.and_then(|source| session.source(source));
        source.map(|source| source.label().to_owned())
    };
    assert_eq!(active(&window).as_deref(), Some("other.log"));
    click_on(&mut window, "app.log", 1);
    assert_eq!(active(&window).as_deref(), Some("app.log"));
    assert_eq!(place(&mut window), Some(4));
    window.act(vec![key(Key::ArrowDown)]);
    assert_eq!(active(&window).as_deref(), Some("app.log"));
    window.act(vec![key(Key::Enter)]);
    assert_eq!(active(&window).as_deref(), Some("other.log"));
    assert_eq!(place(&mut window), Some(7));
}

#[test]
fn the_list_takes_the_keyboard_and_delete_removes() {
    let mut window = two_files();
    window.act(vec![key(Key::Delete)]);
    assert_eq!(bookmarked(&window), [4, 7], "nothing is marked yet");
    window.act(vec![key(Key::Home)]);
    window.act(vec![key(Key::Delete)]);
    assert_eq!(bookmarked(&window), [7]);
    click_on(&mut window, "Remove", 0);
    assert!(bookmarked(&window).is_empty());
    says(&mut window, "No bookmarks in the open files");
    // Escape leaves it, and the log has the keyboard. With nothing in any
    // list, the panel is only its row of tabs.
    let open = list_top(&window.settle());
    window.act(vec![key_with(Key::B, CTRL)]);
    window.act(vec![key(Key::Escape)]);
    assert!(list_top(&window.settle()) > open + 100.0);
    let shown = window.act(vec![key(Key::End)]);
    assert_eq!(shown.last().map(|row| row.0), Some(500));
}

#[test]
fn a_stale_bookmark_says_why_and_goes_nowhere() {
    let mut window = Window::showing(&lines(1_000));
    click_number(&mut window, 5);
    window.act(vec![key_with(Key::B, CTRL)]);
    let path = window.folder.0.join("app.log");
    rotate(&path, lines(2_000));
    wait_for(&mut window, "stale: the file was rotated or replaced since");
    assert!(signed(&mut window).is_empty(), "no line of the new file");
    let before = rows(&window.settle());
    window.act(vec![key(Key::Home)]);
    window.act(vec![key(Key::Enter)]);
    says(&mut window, "nothing goes there");
    assert_eq!(rows(&window.settle())[0], before[0]);
    window.act(vec![key(Key::Delete)]);
    assert!(bookmarked(&window).is_empty());
}

#[test]
fn a_truncated_file_is_named_as_the_reason() {
    let mut window = Window::showing(&lines(1_000));
    click_number(&mut window, 5);
    window.act(vec![key_with(Key::B, CTRL)]);
    must(fs::write(window.folder.0.join("app.log"), "new\n"));
    wait_for(&mut window, "stale: the file was truncated since");
}

#[test]
fn a_full_list_is_said_until_it_is_dismissed() {
    let mut window = Window::new();
    let limit = must(BookmarkLimit::new(1));
    let session = window.main.workbench_mut().session_mut();
    *session.bookmarks_mut() = Bookmarks::new(limit);
    let mut window = window.then_showing(&lines(100));
    click_number(&mut window, 1);
    click_number(&mut window, 2);
    says(&mut window, "already 1 bookmarks, the most allowed");
    assert_eq!(bookmarked(&window), [1]);
    click_on(&mut window, "Dismiss", 0);
    assert!(!window.text().contains("the most allowed"));
}

#[test]
fn results_and_bookmarks_share_the_panel() {
    let mut window = two_files();
    let search = |window: &mut Window, text: &str| {
        window.act(vec![key_with(Key::F, CTRL)]);
        window.act(vec![Event::Text(text.to_owned())]);
        window.act(vec![key(Key::Enter)]);
    };
    search(&mut window, "line 49");
    assert!(list(&mut window).contains(&"line 491".to_owned()));
    click_on(&mut window, "Bookmarks", 1);
    says(&mut window, "2 bookmarks in 2 files");
    click_on(&mut window, "Matches", 0);
    assert!(!window.text().contains("2 bookmarks in 2 files"));
    // A new search shows what it finds.
    click_on(&mut window, "Bookmarks", 1);
    search(&mut window, "line 48");
    assert!(list(&mut window).contains(&"line 481".to_owned()));
    // Ending it leaves the bookmarks.
    window.act(vec![key(Key::Escape)]);
    says(&mut window, "2 bookmarks in 2 files");
}

#[test]
fn a_long_list_draws_only_what_is_in_view() {
    let drawn = |count: u64| {
        let mut window = Window::showing(&lines(6_000));
        let workbench = window.main.workbench_mut();
        let Some(view) = workbench.view() else {
            panic!("no file is shown");
        };
        let (source, generation) = (view.source.id(), view.rows.generation());
        let mut offset = 0;
        for line in 1..=count {
            let bookmark = logsy_app::Bookmark {
                source,
                generation,
                line,
                offset: logsy_model::ByteOffset::new(offset),
            };
            let bookmarks = workbench.session_mut().bookmarks_mut();
            must(bookmarks.toggle(bookmark).map(|_| ()));
            offset += format!("line {line}\n").len() as u64;
        }
        window.act(vec![key_with(Key::B, CTRL)]);
        texts(&window.settle()).len()
    };
    assert_eq!(drawn(50), drawn(5_000));
}

#[test]
fn a_window_with_bookmarks_is_idle() {
    let mut window = two_files();
    let output = window.settle();
    for viewport in output.viewport_output.values() {
        assert!(
            viewport.repaint_delay > std::time::Duration::from_secs(3_600),
            "{:?}",
            window.ctx.repaint_causes()
        );
    }
}

#[test]
fn the_sign_is_as_tall_as_a_line_and_the_count_names_one_file() {
    let mut window = Window::showing(&lines(1_000));
    click_number(&mut window, 4);
    let output = window.settle();
    let heights = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Path(path) if path.fill == NEUTRAL_VIOLET.accent => {
                let bounds = Rect::from_points(&path.points);
                (bounds.max.x < 20.0).then(|| bounds.height())
            }
            _ => None,
        });
    let heights: Vec<f32> = heights.collect();
    assert!(!heights.is_empty());
    for height in heights {
        assert!((height - sizes::BOOKMARK[1]).abs() < 0.5, "{height}");
    }
    window.act(vec![key_with(Key::B, CTRL)]);
    says(&mut window, "1 bookmark in app.log, 1 current");
}

#[test]
fn the_sign_fits_beside_long_numbers() {
    let mut window = Window::showing(&lines(123_456));
    window.act(vec![key(Key::End)]);
    click_number(&mut window, 123_450);
    let output = window.settle();
    let numbers = texts(&output);
    let number = numbers.iter().find(|(_, text)| text == "123450");
    let left = number.map_or(0.0, |(rect, _)| rect.min.x);
    // The sign has a lane of its own, with room before the number.
    assert!(2.0 * sizes::SPACE + sizes::BOOKMARK[0] <= left, "{left}");
    assert_eq!(signs(&output).len(), 1);
    // A click beside the text is none on a number.
    click(&mut window, pos2(300.0, 300.0));
    assert_eq!(bookmarked(&window), [123_450]);
}

#[test]
fn long_draft_and_annotated_removal_are_guarded() {
    let mut w = two_files();
    w.act(vec![key(Key::Home)]);
    click_on(&mut w, "Edit note", 0);
    w.act(vec![Event::Paste(format!("keep{}", "x".repeat(16384)))]);
    click_on(&mut w, "Apply note", 0);
    says(&mut w, "16384");
    says(&mut w, "keep");
    click_on(&mut w, "Cancel", 0);
    let mark = w.main.workbench().listed_bookmarks()[0].marked;
    must(
        w.main
            .workbench_mut()
            .session_mut()
            .bookmarks_mut()
            .annotate(mark, "keep"),
    );
    click_on(&mut w, "Remove", 0);
    assert_eq!(bookmarked(&w), [4, 7]);
    click_on(&mut w, "Remove both", 0);
    assert_eq!(bookmarked(&w), [7]);
}

#[test]
fn keyboard_note_editing() {
    let mut w = two_files();
    w.act(vec![key(Key::Home)]);
    let back = |w: &mut Window| {
        w.act(vec![key_with(Key::Tab, SHIFT)]);
    };
    for value in ["initial", "updated", ""] {
        back(&mut w);
        back(&mut w);
        w.act(vec![key(Key::Enter)]);
        says(&mut w, "Apply note");
        w.act(vec![key_with(Key::B, CTRL)]);
        says(&mut w, "Apply note");
        if !value.is_empty() {
            w.act(vec![key_with(Key::A, Modifiers::COMMAND)]);
            w.act(vec![Event::Text(value.into())]);
            back(&mut w);
        }
        back(&mut w);
        w.act(vec![key(Key::Enter)]);
        assert_eq!(
            w.main.workbench().listed_bookmarks()[0].annotation,
            (!value.is_empty()).then_some(value)
        );
    }
}

#[test]
fn long_note_leaves_the_line_visible_and_toggle_explains_refusal() {
    let mut w = Window::showing(&lines(100));
    w.act(vec![key_with(Key::ArrowDown, CTRL)]);
    w.act(vec![key_with(Key::F2, CTRL)]);
    let mark = w.main.workbench().listed_bookmarks()[0].marked;
    must(
        w.main
            .workbench_mut()
            .session_mut()
            .bookmarks_mut()
            .annotate(mark, &"long ".repeat(500)),
    );
    w.act(vec![key_with(Key::F2, CTRL)]);
    says(&mut w, "remove the bookmark from the list");
    assert_eq!(bookmarked(&w), [2]);
    w.act(vec![key_with(Key::B, CTRL)]);
    let out = w.settle();
    let top = list_top(&out);
    let drawn = texts(&out);
    assert!(
        drawn
            .iter()
            .any(|(r, t)| r.min.y > top && t == "line 2" && r.max.x < 800.0)
    );
    assert!(
        drawn
            .iter()
            .any(|(r, t)| r.min.y > top && t.contains("long") && r.min.x < 800.0)
    );
    assert!(!w.text().contains("line - current"));
}

/// Regression (#77): in the smallest
/// window with the search bar open, Ctrl + B gave the keyboard to a list
/// that was drawn below the window. The log gives way first, down to one
/// row, so that the list, what has the keyboard and the status bar are seen.
#[test]
fn in_the_smallest_window_the_list_with_the_keyboard_is_in_view() {
    let mut window = Window::showing(&lines(1_000));
    window.ctx.enable_accesskit();
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    click_number(&mut window, 4);
    window.act(vec![key_with(Key::F, CTRL)]);
    window.act(vec![key_with(Key::B, CTRL)]);
    let output = window.settle();
    let tree = Tree::of(&output);
    let (role, focused) = tree.focus();
    let Some(focus) = tree.focus_bounds() else {
        panic!("{role:?} {focused:?} has the keyboard and is not drawn");
    };
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    // Its rows may be wider than the window, which cuts them at the right.
    let seen = screen.y_range().contains(focus.min.y)
        && screen.y_range().contains(focus.max.y)
        && screen.x_range().contains(focus.min.x);
    assert!(seen, "{focused:?} at {focus:?}");
    let drawn = texts(&output);
    for text in ["Bookmarks", "app.log", "read-only"] {
        let place = drawn.iter().find(|(_, shown)| shown == text);
        let Some((place, _)) = place else {
            panic!("{text} is not drawn");
        };
        assert!(screen.contains_rect(*place), "{text} at {place:?}");
    }
    // The log keeps a row.
    let log = log_bounds(&tree);
    assert!(
        log.height() >= sizes::LOG_TEXT && screen.contains_rect(log),
        "the log has {log:?}"
    );
}

/// Where the rows of the log are.
fn log_bounds(tree: &Tree) -> Rect {
    let log = tree
        .all(Role::ListBox)
        .into_iter()
        .find(|node| name(node).starts_with("Log "))
        .and_then(|node| node.bounds());
    let Some(log) = log else {
        panic!("the log is nowhere");
    };
    Rect::from_min_max(
        pos2(log.x0 as f32, log.y0 as f32),
        pos2(log.x1 as f32, log.y1 as f32),
    )
}

/// In the same window, every control that Tab reaches is scrolled into view
/// when it gets the keyboard, also those of the bars that scroll.
#[test]
fn in_the_smallest_window_tab_brings_each_control_into_view() {
    let mut window = Window::showing(&lines(1_000));
    window.ctx.enable_accesskit();
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    click_number(&mut window, 4);
    window.act(vec![key_with(Key::F, CTRL)]);
    window.act(vec![key_with(Key::B, CTRL)]);
    let screen = Rect::from_min_size(Pos2::ZERO, window.size);
    let mut reached = Vec::new();
    loop {
        let tree = Tree::of(&window.settle());
        let focus = tree.focus();
        if reached.contains(&focus) {
            break;
        }
        let Some(bounds) = tree.focus_bounds() else {
            panic!("{focus:?} is nowhere");
        };
        let seen = screen.y_range().contains(bounds.min.y)
            && screen.y_range().contains(bounds.max.y)
            && screen.x_range().contains(bounds.min.x);
        assert!(seen, "{focus:?} at {bounds:?}");
        // A control of the bars above the log is not cut off under it.
        let log = log_bounds(&tree);
        let above_log = bounds.max.y <= log.min.y + 0.5;
        let below_log = bounds.min.y >= log.max.y - 0.5;
        let is_log = focus.1.starts_with("Log ");
        assert!(
            above_log || below_log || is_log,
            "{focus:?} at {bounds:?} is under the log at {log:?}"
        );
        reached.push(focus);
        window.send(vec![key(Key::Tab)]);
    }
    let names: Vec<_> = reached.iter().map(|(_, name)| name.as_str()).collect();
    for control in ["Highlights", "Reader settings", "Bookmarks"] {
        assert!(names.contains(&control), "{control} is not in {names:?}");
    }
}
