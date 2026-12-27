//! The rows on screen, and what scrolls them.

use eframe::egui::{Event, Key, Modifiers, pos2, vec2};
use logsy_app::ui::sizes;

use crate::log_window::{Window, key, lines, press, rows, wheel};
use crate::support::{frame, input, texts};

#[test]
fn rows_are_drawn_with_their_numbers() {
    let mut window = Window::showing(b"first\n\tsecond\nthird");
    assert_eq!(
        rows(&window.settle()),
        [
            (1, "first".to_owned()),
            (2, "    second".to_owned()),
            (3, "third".to_owned())
        ]
    );
}

#[test]
fn only_what_is_in_the_window_is_laid_out() {
    let count = |lines_in_file: usize| {
        let mut window = Window::showing(&lines(lines_in_file));
        texts(&window.settle()).len()
    };
    let few = count(1_000);
    assert!(few < 150, "{few} texts");
    assert_eq!(count(20_000), few);
}

#[test]
fn a_long_line_is_laid_out_only_where_it_is_seen_and_marked_as_cut() {
    let mut contents = b"start".to_vec();
    contents.extend(std::iter::repeat_n(b'x', 200_000));
    contents.extend(b"\nshort\n");
    let mut window = Window::showing(&contents);
    let output = window.settle();
    let longest = texts(&output).iter().map(|(_, text)| text.len()).max();
    assert!(longest < Some(2_000), "{longest:?}");
    let drawn = texts(&output);
    assert_eq!(
        drawn.iter().filter(|(_, text)| text == "cut off").count(),
        1
    );
}

#[test]
fn keys_scroll_by_rows_pages_and_to_both_ends() {
    let mut window = Window::showing(&lines(1_000));
    let page = rows(&window.settle()).len() as u64;
    let first = |window: &mut Window, pressed: Key| window.act(vec![key(pressed)])[0].0;
    assert_eq!(first(&mut window, Key::ArrowDown), 2);
    assert_eq!(first(&mut window, Key::ArrowDown), 3);
    assert_eq!(first(&mut window, Key::ArrowUp), 2);
    assert_eq!(first(&mut window, Key::PageDown), 1 + page);
    assert_eq!(first(&mut window, Key::PageUp), 2);
    assert_eq!(first(&mut window, Key::End), 1_001 - page);
    assert_eq!(first(&mut window, Key::Home), 1);
}

#[test]
fn the_wheel_scrolls_three_rows_for_a_notch() {
    let mut window = Window::showing(&lines(1_000));
    assert_eq!(window.act(wheel(-1.0, Modifiers::NONE))[0].0, 4);
    assert_eq!(window.act(wheel(-2.0, Modifiers::NONE))[0].0, 10);
    assert_eq!(window.act(wheel(1.0, Modifiers::NONE))[0].0, 7);
    // Parts of a notch add up.
    for _ in 0..10 {
        window.act(wheel(-0.1, Modifiers::NONE));
    }
    let line = window.act(Vec::new())[0].0;
    assert!((9..=10).contains(&line), "line {line}");
}

#[test]
fn keys_belong_to_the_control_that_has_the_focus() {
    let mut window = Window::showing(&lines(1_000));
    let scroll_bar = window.act(Vec::new());
    let other = eframe::egui::Id::unique("another control");
    let main = &mut window.main;
    let output = frame(&window.ctx, input(vec![key(Key::PageDown)]), |ui| {
        ui.memory_mut(|memory| memory.request_focus(other));
        main.draw(ui);
    });
    drop(output);
    assert_eq!(window.act(Vec::new())[0], scroll_bar[0]);
}

#[test]
fn taking_the_handle_of_the_scroll_bar_does_not_move_it() {
    let mut window = Window::showing(&lines(200));
    let before = window.act(vec![key(Key::End)]);
    // Above the search bar and the results panel below the log.
    let near_its_end = pos2(1000.0 - sizes::SCROLL_BAR / 2.0, 570.0);
    window.act(vec![Event::PointerMoved(near_its_end)]);
    let held = window.act(vec![press(near_its_end, true)]);
    assert_eq!(held[0], before[0]);
    let by_a_hair = window.act(vec![Event::PointerMoved(near_its_end - vec2(0.0, 30.0))]);
    let moved = before[0].0 - by_a_hair[0].0;
    assert!((1..30).contains(&moved), "moved by {moved} lines");
}

#[test]
fn smaller_rows_at_the_end_still_fill_the_window() {
    let mut window = Window::showing(&lines(1_000));
    let before = window.act(vec![key(Key::End)]);
    let after = window.act(wheel(-4.0, Modifiers::CTRL));
    assert!(after.len() > before.len());
    assert_eq!(after.last().map(|row| row.0), Some(1_000));
}

#[test]
fn ctrl_and_the_wheel_change_the_size_and_keep_the_place() {
    let mut window = Window::showing(&lines(1_000));
    window.act(vec![key(Key::PageDown)]);
    let before = window.act(Vec::new());
    let larger = window.act(wheel(4.0, Modifiers::CTRL));
    assert_eq!(window.main.log().font_size(), sizes::LOG_TEXT + 4.0);
    assert_eq!(larger[0], before[0]);
    assert!(larger.len() < before.len(), "larger rows, so fewer");
    for (notches, size) in [(99.0, sizes::LOG_TEXT_MAX), (-99.0, sizes::LOG_TEXT_MIN)] {
        let zoomed = window.act(wheel(notches, Modifiers::CTRL));
        assert_eq!(window.main.log().font_size(), size);
        assert_eq!(zoomed[0], before[0]);
    }
    assert_eq!((sizes::LOG_TEXT_MIN, sizes::LOG_TEXT_MAX), (10.0, 24.0));
}

#[test]
fn a_scroll_bar_that_is_held_still_reads_nothing() {
    let mut window = Window::showing(&lines(10_000));
    let x = 1000.0 - sizes::SCROLL_BAR / 2.0;
    window.act(vec![Event::PointerMoved(pos2(x, 125.0))]);
    window.act(vec![press(pos2(x, 125.0), true)]);
    window.send(vec![Event::PointerMoved(pos2(x, 350.0))]);
    // It settles only once nothing is read any more.
    window.settle();
    for _ in 0..20 {
        window.send(Vec::new());
        let view = window.main.workbench_mut().view();
        assert!(view.is_some_and(|view| !view.rows.is_waiting()));
    }
}

#[test]
fn dragging_the_scroll_bar_moves_through_the_file() {
    let mut window = Window::showing(&lines(10_000));
    let x = 1000.0 - sizes::SCROLL_BAR / 2.0;
    let at = |y: f32| pos2(x, y);
    window.act(vec![Event::PointerMoved(at(125.0))]);
    window.act(vec![press(at(125.0), true)]);
    let middle = window.act(vec![Event::PointerMoved(at(350.0))]);
    let line = middle[0].0;
    assert!((4_000..6_000).contains(&line), "line {line}");
    let end = window.act(vec![Event::PointerMoved(at(2_000.0))]);
    assert_eq!(end.last().map(|row| row.0), Some(10_000));
    let start = window.act(vec![Event::PointerMoved(at(-500.0))]);
    assert_eq!(start[0].0, 1);
    let released = window.act(vec![
        press(at(-500.0), false),
        Event::PointerMoved(at(300.0)),
    ]);
    assert_eq!(released[0].0, 1, "it is not held any more");
}

#[test]
fn sideways_scrolling_shows_later_columns() {
    let line: String = (0..300).map(|n| format!("{n:03} ")).collect();
    let mut window = Window::showing(line.as_bytes());
    assert!(rows(&window.settle())[0].1.starts_with("000 001"));
    let moved = window.act(vec![key(Key::ArrowRight)]);
    assert!(moved[0].1.starts_with("002 003"), "{moved:?}");
    let moved = window.act(wheel(-1.0, Modifiers::SHIFT));
    assert!(moved[0].1.starts_with("004 005"), "{moved:?}");
    let back = window.act(vec![key(Key::ArrowLeft); 9]);
    assert!(back[0].1.starts_with("000 001"), "{back:?}");
}

#[test]
fn hostile_text_is_drawn_as_signs_on_one_line() {
    let mut window = Window::showing("a\0b\x1b[2J\u{202e}c\rd\u{2028}e\nnext\n".as_bytes());
    assert_eq!(
        rows(&window.settle()),
        [
            (1, "aNULbESC[2JU+202EcCRdU+2028e".to_owned()),
            (2, "next".to_owned())
        ]
    );
}

#[test]
fn the_status_bar_says_what_the_file_is() {
    let mut window = Window::showing(b"\xEF\xBB\xBFone\ntwo\n");
    let text = window.text();
    for expected in ["UTF-8 with BOM", "11 bytes", "2 lines", "read-only"] {
        assert!(text.contains(expected), "{expected} not in {text}");
    }
}

#[test]
fn a_file_that_cannot_be_opened_says_why() {
    let mut window = Window::new();
    let path = window.folder.0.join("missing.log");
    window.main.open(&[path]);
    let text = window.text();
    assert!(text.contains("This file is not open"), "{text}");
    assert!(text.contains("missing.log"), "{text}");
}

#[test]
fn an_empty_file_is_shown_as_such() {
    let mut window = Window::showing(b"");
    let text = window.text();
    assert!(text.contains("0 lines"), "{text}");
    assert!(rows(&window.settle()).is_empty());
}

#[test]
fn several_paths_show_the_first() {
    let mut window = Window::new();
    let paths = ["a", "b", "c"].map(|name| window.log(name, name.as_bytes()));
    window.main.open(&paths);
    assert_eq!(rows(&window.settle()), [(1, "a".to_owned())]);
    assert_eq!(window.main.workbench().session().tabs().len(), 3);
}
