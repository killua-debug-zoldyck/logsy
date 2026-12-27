//! Selecting and copying with made-up mouse and keys. The clipboard is
//! never touched: egui only says what it would copy.

use std::fs;
use std::time::{Duration, Instant};

use eframe::egui::{
    Event, FullOutput, Key, Modifiers, OutputCommand, Pos2, Rect, Shape, ViewportId, pos2,
};
use logsy_app::ui::NEUTRAL_VIOLET;
use logsy_app::{CopyLimit, WorkbenchConfig};

use crate::log_window::{Window, key, key_with, lines, press, rows};
use crate::support::{all_text, must, texts};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(10);

const SHIFT: Modifiers = Modifiers::SHIFT;
const CTRL_SHIFT: Modifiers = Modifiers::CTRL.plus(Modifiers::SHIFT);

/// The selected source bytes, from the anchor to the active end.
fn selected(window: &mut Window) -> Option<(u64, u64)> {
    let view = window.main.workbench_mut().view()?;
    let selection = view.selection()?;
    Some((selection.anchor().get(), selection.active().get()))
}

/// Where `text` is drawn.
fn place_of(window: &mut Window, text: &str) -> Rect {
    let drawn = texts(&window.settle());
    match drawn.iter().find(|(_, drawn)| drawn == text) {
        Some((rect, _)) => *rect,
        None => panic!("{text:?} is not in {drawn:?}"),
    }
}

/// Just right of the left edge of a row's text.
fn left_of(rect: Rect) -> Pos2 {
    pos2(rect.min.x + 1.0, rect.center().y)
}

fn right_of(rect: Rect) -> Pos2 {
    pos2(rect.max.x + 30.0, rect.center().y)
}

fn press_at(window: &mut Window, at: Pos2) {
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![press(at, true)]);
}

fn drag(window: &mut Window, from: Pos2, to: Pos2) {
    press_at(window, from);
    window.send(vec![Event::PointerMoved(to)]);
    window.act(vec![press(to, false)]);
}

/// The places in the log that are filled as selected text.
fn filled(window: &mut Window) -> Vec<Rect> {
    let output = window.settle();
    let shapes = output.shapes.iter();
    shapes
        .filter_map(|clipped| match &clipped.shape {
            // The caret is thinner than any letter, and the tab is higher up, in
            // the row of tabs below the menu bar. Switches and tabs that are
            // on below the log are filled alike.
            Shape::Rect(shape)
                if shape.fill == NEUTRAL_VIOLET.selection
                    && shape.rect.width() > 2.0
                    && shape.rect.min.y > 62.0
                    && crate::search::is_in_log(&output, shape.rect) =>
            {
                Some(shape.rect.intersect(clipped.clip_rect))
            }
            _ => None,
        })
        .collect()
}

/// The text that a frame asks to put on the clipboard.
fn copied_by(output: &FullOutput) -> Option<String> {
    let mut commands = output.platform_output.commands.iter();
    commands.find_map(|command| match command {
        OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    })
}

/// What is copied after `events`, however long the task takes.
fn copied_after(window: &mut Window, events: Vec<Event>) -> String {
    let started = Instant::now();
    let mut output = window.send(events);
    loop {
        if let Some(text) = copied_by(&output) {
            return text;
        }
        assert!(started.elapsed() < DEADLINE, "nothing is copied");
        std::thread::sleep(Duration::from_millis(1));
        output = window.send(Vec::new());
    }
}

/// What Ctrl + C copies.
pub fn copied(window: &mut Window) -> String {
    copied_after(window, vec![Event::Copy])
}

/// Presses Ctrl + C, which copies nothing and says `reason`.
fn refused(window: &mut Window, reason: &str) {
    let started = Instant::now();
    let mut output = window.send(vec![Event::Copy]);
    while !all_text(&output).contains(reason) {
        assert_eq!(copied_by(&output), None);
        assert!(started.elapsed() < DEADLINE, "{reason:?} is never said");
        std::thread::sleep(Duration::from_millis(1));
        output = window.send(Vec::new());
    }
}

#[test]
fn dragging_selects_from_byte_to_byte_in_both_directions() {
    let mut window = Window::showing(b"first\nsecond\nthird\n");
    let first = place_of(&mut window, "first");
    let third = place_of(&mut window, "third");
    drag(&mut window, left_of(first), right_of(third));
    assert_eq!(selected(&mut window), Some((0, 18)));
    assert_eq!(copied(&mut window), "first\nsecond\nthird");
    drag(&mut window, right_of(third), left_of(first));
    assert_eq!(selected(&mut window), Some((18, 0)));
    assert_eq!(copied(&mut window), "first\nsecond\nthird");
}

#[test]
fn what_is_selected_is_what_is_filled() {
    let mut window = Window::showing(b"a first line\nsecond\n");
    let first = place_of(&mut window, "a first line");
    let second = place_of(&mut window, "second");
    assert!(filled(&mut window).is_empty());
    window.act(vec![key_with(Key::End, SHIFT)]);
    let text = filled(&mut window);
    assert_eq!(text.len(), 1);
    assert!((text[0].min.x - first.min.x).abs() < 1.0);
    assert!((text[0].max.x - first.max.x).abs() < 1.0, "only the text");
    window.act(vec![key_with(Key::ArrowRight, SHIFT)]);
    let with_end = filled(&mut window);
    assert_eq!(with_end.len(), 1, "nothing of the second line");
    assert!(
        with_end[0].max.x > first.max.x + 3.0,
        "the line's end shows"
    );
    window.act(vec![key_with(Key::ArrowRight, SHIFT)]);
    let both = filled(&mut window);
    assert_eq!(both.len(), 2);
    let letter = second.width() / 6.0;
    assert!((both[1].width() - letter).abs() < 1.0, "one letter of it");
}

#[test]
fn a_click_sets_the_place_and_shift_click_extends() {
    let mut window = Window::showing(b"first\nsecond\nthird\n");
    let first = place_of(&mut window, "first");
    let third = place_of(&mut window, "third");
    press_at(&mut window, right_of(first));
    window.act(vec![press(right_of(first), false)]);
    assert_eq!(selected(&mut window), Some((5, 5)));
    for event in [vec![Event::Copy], Vec::new(), Vec::new()] {
        assert_eq!(copied_by(&window.send(event)), None, "nothing is selected");
    }

    let at = left_of(third);
    let shifted = |pressed| Event::PointerButton {
        pos: at,
        button: eframe::egui::PointerButton::Primary,
        pressed,
        modifiers: SHIFT,
    };
    window.send(vec![
        Event::ModifiersChanged(SHIFT),
        Event::PointerMoved(at),
    ]);
    window.send(vec![shifted(true)]);
    window.act(vec![
        shifted(false),
        Event::ModifiersChanged(Modifiers::NONE),
    ]);
    assert_eq!(selected(&mut window), Some((5, 13)));
}

#[test]
fn a_double_click_selects_a_word_and_a_triple_click_the_line() {
    let mut window = Window::showing(b"user_1 failed\nnext\n");
    let row = place_of(&mut window, "user_1 failed");
    let at = pos2(row.min.x + 8.0, row.center().y);
    window.send(vec![Event::PointerMoved(at)]);
    for _ in 0..2 {
        window.send(vec![press(at, true)]);
        window.send(vec![press(at, false)]);
    }
    assert_eq!(selected(&mut window), Some((0, 6)));
    window.send(vec![press(at, true)]);
    window.send(vec![press(at, false)]);
    assert_eq!(selected(&mut window), Some((0, 14)));
}

#[test]
fn every_place_on_screen_leads_to_its_own_bytes() {
    let wide = "a\tb漢字e\u{301}z\u{0}q";
    let utf16: Vec<u8> = format!("\u{feff}{wide}\n")
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut invalid = wide.as_bytes().to_vec();
    invalid.extend(b"\xff\xfe!\n");
    for contents in [format!("{wide}\n").into_bytes(), utf16, invalid] {
        let mut window = Window::showing(&contents);
        let row = rows(&window.settle());
        assert_eq!(row.len(), 1);
        let place = place_of(&mut window, &row[0].1);
        // From left to right: the places never go back, stand between
        // characters, and reach both ends.
        let mut seen = vec![];
        let mut x = place.min.x - 3.0;
        while x < place.max.x + 10.0 {
            let at = pos2(x, place.center().y);
            press_at(&mut window, at);
            window.send(vec![press(at, false)]);
            // Too slow for a double click.
            window.send(vec![Event::PointerMoved(pos2(x, place.center().y + 40.0))]);
            for _ in 0..40 {
                window.send(Vec::new());
            }
            if let Some((_, at)) = selected(&mut window)
                && seen.last() != Some(&at)
            {
                seen.push(at);
            }
            x += 2.0;
        }
        assert!(seen.is_sorted(), "{seen:?}");
        let utf8 = contents[0] != 0xff;
        let expected: &[u64] = if utf8 {
            &[0, 1, 2, 3, 6, 9]
        } else {
            &[2, 4, 6, 8, 10, 12]
        };
        assert_eq!(&seen[..6], expected, "before a, tab, b and the wide ones");
        let terminator = if utf8 { 1 } else { 2 };
        assert_eq!(seen.last(), Some(&(contents.len() as u64 - terminator)));
        // A click on the name of a character never lands inside it.
        let nul = contents.iter().rposition(|byte| *byte == b'q');
        assert!(seen.contains(&(nul.unwrap_or(0) as u64)), "{seen:?}");
    }
}

#[test]
fn dragging_past_the_edge_scrolls() {
    let mut window = Window::showing(&lines(500));
    let first = place_of(&mut window, "line 1");
    press_at(&mut window, left_of(first));
    window.send(vec![Event::PointerMoved(pos2(300.0, 900.0))]);
    for _ in 0..200 {
        let output = window.send(Vec::new());
        let next = output.viewport_output[&ViewportId::ROOT].repaint_delay;
        assert!(next.is_zero(), "the pointer rests, the text does not");
        std::thread::sleep(Duration::from_millis(1));
    }
    let shown = rows(&window.send(vec![press(pos2(300.0, 900.0), false)]));
    assert!(shown[0].0 > 30, "it only came to {shown:?}");
    let (anchor, active) = selected(&mut window).unwrap_or_default();
    assert_eq!(anchor, 0);
    let text = copied(&mut window);
    assert_eq!(text.len() as u64, active);
    assert!(text.starts_with("line 1\nline 2\n"));
}

#[test]
fn shift_and_the_movement_keys_extend() {
    let mut window = Window::showing(b"first\nsecond\nthird");
    for (pressed, modifiers, expected) in [
        (Key::ArrowRight, SHIFT, (0, 1)),
        (Key::ArrowDown, SHIFT, (0, 7)),
        (Key::End, SHIFT, (0, 12)),
        (Key::ArrowRight, SHIFT, (0, 13)),
        (Key::ArrowLeft, SHIFT, (0, 12)),
        (Key::ArrowUp, SHIFT, (0, 5)),
        (Key::ArrowUp, SHIFT, (0, 0)),
        (Key::End, CTRL_SHIFT, (0, 18)),
        (Key::Home, SHIFT, (0, 13)),
        (Key::Home, CTRL_SHIFT, (0, 0)),
        (Key::PageDown, SHIFT, (0, 18)),
    ] {
        window.act(vec![key_with(pressed, modifiers)]);
        assert_eq!(selected(&mut window), Some(expected), "{pressed:?}");
    }
    window.act(vec![key_with(Key::A, Modifiers::CTRL)]);
    assert_eq!(selected(&mut window), Some((0, 18)));
    window.act(vec![key(Key::Escape)]);
    assert_eq!(selected(&mut window), None);
    // The view keeps the keyboard.
    window.act(vec![key_with(Key::ArrowRight, SHIFT)]);
    assert_eq!(selected(&mut window), Some((0, 1)));
}

#[test]
fn the_active_end_stays_in_view() {
    let mut window = Window::showing(&lines(500));
    for _ in 0..60 {
        window.act(vec![key_with(Key::ArrowDown, SHIFT)]);
    }
    let shown = window.act(Vec::new());
    assert_eq!(shown.last().map(|row| row.0), Some(61));
    for _ in 0..60 {
        window.act(vec![key_with(Key::ArrowUp, SHIFT)]);
    }
    assert_eq!(window.act(Vec::new())[0].0, 1);

    window.act(vec![key_with(Key::End, CTRL_SHIFT)]);
    let shown = window.act(Vec::new());
    assert_eq!(shown.last().map(|row| row.0), Some(500));
    // Away from it with the bar or the wheel, and back with one key.
    window.act(vec![key(Key::Home)]);
    window.act(vec![key_with(Key::ArrowLeft, SHIFT)]);
    let shown = window.act(Vec::new());
    assert_eq!(shown.last().map(|row| row.0), Some(500));
}

#[test]
fn the_active_end_of_a_long_line_comes_into_view_sideways() {
    let mut window = Window::showing(format!("{}END\n", "x".repeat(1_000)).as_bytes());
    window.act(vec![key_with(Key::End, SHIFT)]);
    let shown = window.act(Vec::new());
    assert!(shown[0].1.ends_with("END"), "{shown:?}");
    window.act(vec![key_with(Key::Home, SHIFT)]);
    assert!(window.act(Vec::new())[0].1.starts_with("xxx"));
    assert_eq!(selected(&mut window), Some((0, 0)));
    assert!(!window.act(Vec::new())[0].1.contains("END"));
}

#[test]
fn a_line_that_is_cut_off_is_selected_to_its_shown_end_and_copied_whole() {
    let long = "y".repeat(40_000);
    let mut window = Window::showing(format!("{long}\nnext\n").as_bytes());
    window.act(vec![key_with(Key::End, SHIFT)]);
    let (_, shown_end) = selected(&mut window).unwrap_or_default();
    assert!((1_000..40_000).contains(&shown_end), "{shown_end}");
    window.act(vec![
        key_with(Key::Home, SHIFT),
        key_with(Key::ArrowDown, SHIFT),
    ]);
    assert_eq!(selected(&mut window), Some((0, 40_001)));
    assert_eq!(copied(&mut window), format!("{long}\n"));
}

#[test]
fn a_copy_says_what_it_changed_and_what_it_refused() {
    let mut window = Window::showing(b"a\xffb\xfec\n");
    window.act(vec![key_with(Key::A, Modifiers::CTRL)]);
    assert_eq!(copied(&mut window), "a\u{fffd}b\u{fffd}c\n");
    assert!(window.text().contains("2 invalid"), "{}", window.text());

    let mut window = Window::with_config(WorkbenchConfig {
        copy: must(CopyLimit::new(10)),
        ..WorkbenchConfig::default()
    });
    let path = window.log("app.log", b"more than ten bytes\n");
    window.main.open(&[path]);
    window.settle();
    window.act(vec![key_with(Key::A, Modifiers::CTRL)]);
    refused(&mut window, "20 bytes long and at most 10");
}

#[test]
fn a_copy_takes_what_was_selected_when_it_was_asked() {
    let mut window = Window::showing(&lines(100));
    window.act(vec![key_with(Key::ArrowDown, SHIFT)]);
    let text = copied_after(&mut window, vec![Event::Copy, key(Key::Escape)]);
    assert_eq!(selected(&mut window), None);
    assert_eq!(text, "line 1\n");
}

#[test]
fn a_selection_of_a_rotated_file_is_not_shown_and_not_copied() {
    let mut window = Window::showing(b"old text\n");
    window.act(vec![key_with(Key::A, Modifiers::CTRL)]);
    let path = window.folder.0.join("app.log");
    must(fs::rename(&path, window.folder.0.join("app.log.1")));
    must(fs::write(&path, "other text\n"));
    let started = Instant::now();
    while !window.text().contains("rotated") {
        assert!(started.elapsed() < Duration::from_secs(10));
    }
    assert!(filled(&mut window).is_empty());
    refused(&mut window, "select the text again");
    // A new one begins in the new file.
    window.act(vec![key_with(Key::ArrowRight, SHIFT)]);
    assert_eq!(copied(&mut window), "o");
}

#[test]
fn each_tab_keeps_its_selection() {
    let mut window = Window::showing(b"one\n");
    window.act(vec![key_with(Key::A, Modifiers::CTRL)]);
    let other = window.log("other.log", b"other\n");
    window.main.open(&[other]);
    window.settle();
    assert_eq!(selected(&mut window), None);
    crate::tabs::click_on(&mut window, "app.log", 0);
    assert_eq!(selected(&mut window), Some((0, 4)));
}
