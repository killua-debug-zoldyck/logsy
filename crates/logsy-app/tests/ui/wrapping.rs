//! Wrapping long lines: a line is laid out on as many rows as it
//! needs, only the lines in view are laid out, and selecting, copying,
//! search marks, bookmarks and going to a line stay right.

use std::time::Duration;

use eframe::egui::{Event, FullOutput, Key, Modifiers, Pos2, Rect, Shape, ViewportId, pos2};
use logsy_app::ui::NEUTRAL_VIOLET;

use crate::accessible::tree;
use crate::log_window::{Window, key, key_with, press};
use crate::search::search;
use crate::support::texts;

const CTRL: Modifiers = Modifiers::CTRL;

/// 60 words of five characters, `w000` to `w059`: 300 characters, three rows
/// or more in a window 1,000 points wide.
fn long_line() -> String {
    (0..60).map(|word| format!("w{word:03} ")).collect()
}

/// A log of three lines, the second long.
fn three_lines() -> Vec<u8> {
    format!("short\n{}\nafter\n", long_line()).into_bytes()
}

/// `count` long lines, each starting with its number.
fn long_lines(count: usize) -> Vec<u8> {
    (1..=count)
        .flat_map(|line| format!("L{line} {}\n", long_line()).into_bytes())
        .collect()
}

/// Switches wrapping on in the Reader settings, with the keyboard.
fn wrap_on(window: &mut Window) {
    window.act(vec![key_with(Key::Comma, CTRL)]);
    for _ in 0..20 {
        if tree(window).focus().1 == "Wrap long lines" {
            window.act(vec![key(Key::Space)]);
            window.act(vec![key(Key::Escape)]);
            return;
        }
        window.act(vec![key(Key::Tab)]);
    }
    panic!("Tab never reaches the wrap switch");
}

fn wrapped(contents: &[u8]) -> Window {
    let mut window = Window::showing(contents);
    window.ctx.enable_accesskit();
    wrap_on(&mut window);
    assert!(window.main.log().reader().wraps());
    window
}

/// The log text drawn that holds `part`: where its rows are, and the text.
fn drawn(output: &FullOutput, part: &str) -> Vec<(Vec<Rect>, String)> {
    let shapes = output.shapes.iter();
    let found = shapes.filter_map(|clipped| match &clipped.shape {
        Shape::Text(text) if text.galley.text().contains(part) && text.pos.x > 40.0 => {
            let rows = text.galley.rows.iter();
            let rows = rows.map(|row| row.rect().translate(text.pos.to_vec2()));
            Some((rows.collect(), text.galley.text().to_owned()))
        }
        _ => None,
    });
    found.collect()
}

/// The rows of the log text that holds `part`: the topmost one, since the
/// list of search results below the log can show the line too.
fn rows_of(output: &FullOutput, part: &str) -> Vec<Rect> {
    let found = drawn(output, part).into_iter().map(|(rows, _)| rows);
    let top = |rows: &Vec<Rect>| rows.first().map_or(f32::INFINITY, |row| row.min.y);
    let topmost = found.min_by(|a, b| top(a).total_cmp(&top(b)));
    topmost.unwrap_or_else(|| panic!("{part:?} is not drawn"))
}

/// Where the number of a line is drawn.
fn number_of(output: &FullOutput, line: u64) -> Rect {
    let found = texts(output)
        .into_iter()
        .find(|(rect, text)| rect.min.x < 100.0 && *text == line.to_string());
    match found {
        Some((rect, _)) => rect,
        None => panic!("line {line} is not in view"),
    }
}

/// The numbers of the lines in view, from the top, below the menu bar and
/// the row of tabs.
fn numbers(output: &FullOutput) -> Vec<u64> {
    let found = texts(output).into_iter();
    let numbers = found.filter(|(rect, _)| rect.min.x < 100.0 && rect.min.y > 66.0);
    numbers
        .filter_map(|(_, text)| text.parse::<u64>().ok())
        .collect()
}

fn click(window: &mut Window, at: Pos2) {
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![press(at, true)]);
    window.act(vec![press(at, false)]);
}

/// The selected source bytes, from the anchor to the active end.
fn selected(window: &mut Window) -> Option<(u64, u64)> {
    let view = window.main.workbench_mut().view()?;
    let selection = view.selection()?;
    Some((selection.anchor().get(), selection.active().get()))
}

/// Where the log's text area ends at the bottom.
fn log_bottom(window: &Window) -> f32 {
    // The scroll bar along the bottom, and the status bar below it.
    window.size.y - 40.0
}

#[test]
fn a_long_line_takes_several_rows_below_its_number() {
    let mut window = Window::showing(&three_lines());
    window.ctx.enable_accesskit();
    let output = window.settle();
    assert_eq!(rows_of(&output, "w000").len(), 1, "one row while unwrapped");
    wrap_on(&mut window);
    let output = window.settle();
    let rows = rows_of(&output, "w000");
    assert!(rows.len() >= 3, "{} rows", rows.len());
    let number = number_of(&output, 2);
    assert!((number.center().y - rows[0].center().y).abs() < 3.0);
    let after = rows_of(&output, "after");
    let last = rows.last().map_or(0.0, |row| row.max.y);
    assert!(after[0].min.y >= last, "the next line starts below");
    // Every row is in the text area; none starts left of it.
    assert!(rows.iter().all(|row| row.min.x >= number.max.x));
    let widest = rows.iter().map(Rect::width).fold(0.0, f32::max);
    assert!(widest < window.size.x, "{widest}");
}

#[test]
fn only_the_lines_in_view_are_laid_out() {
    let mut window = wrapped(&long_lines(10_000));
    let output = window.settle();
    let shown = numbers(&output);
    assert!(!shown.is_empty() && shown.len() < 30, "{shown:?}");
    let laid_out = drawn(&output, "w000");
    assert_eq!(laid_out.len(), shown.len(), "one text per line in view");
    // The window of rows is exactly the lines in view.
    let view = window.main.workbench_mut().view();
    let window_rows = view.map(|view| (view.rows.window().len(), view.rows.page_rows()));
    // Page Down moves by the lines in view but one.
    let page = shown.len() as i64 - 1;
    assert_eq!(window_rows, Some((shown.len(), page.max(1))));
    for (rows, _) in laid_out {
        let bottom = rows.last().map_or(0.0, |row| row.max.y);
        assert!(bottom <= log_bottom(&window), "{bottom}");
    }
}

#[test]
fn the_last_line_is_in_view_at_the_end() {
    let mut window = wrapped(&long_lines(500));
    window.act(vec![key_with(Key::End, CTRL)]);
    let output = window.settle();
    let shown = numbers(&output);
    assert_eq!(shown.last(), Some(&500), "{shown:?}");
    let rows = rows_of(&output, "L500 ");
    let bottom = rows.last().map_or(0.0, |row| row.max.y);
    assert!(bottom <= log_bottom(&window), "{bottom}");
    // Scrolling up by one line moves by one line.
    window.act(vec![key(Key::ArrowUp)]);
    let output = window.settle();
    let up = numbers(&output);
    assert_eq!(up.first(), Some(&(shown[0] - 1)), "{up:?} after {shown:?}");
}

#[test]
fn going_to_a_line_shows_it_at_the_top() {
    let mut window = wrapped(&long_lines(1_000));
    window.act(vec![key_with(Key::G, CTRL)]);
    window.act(vec![Event::Text("500".to_owned())]);
    window.act(vec![key(Key::Enter)]);
    let output = window.settle();
    assert_eq!(numbers(&output).first(), Some(&500));
    assert!(drawn(&output, "L500 ").len() == 1);
}

#[test]
fn a_click_in_a_lower_row_places_the_caret_there() {
    let mut window = wrapped(&three_lines());
    let output = window.settle();
    let rows = rows_of(&output, "w000");
    let line_start = "short\n".len() as u64;
    // Left of the second row: the first character of that row.
    let second = rows[1];
    click(&mut window, pos2(second.min.x + 1.0, second.center().y));
    let (anchor, active) = selected(&mut window).unwrap_or_default();
    assert_eq!(anchor, active);
    let first_row_chars = output_row_chars(&output, "w000", 0);
    assert_eq!(active, line_start + first_row_chars as u64);
}

/// How many characters the row `index` of the text holding `part` has.
fn output_row_chars(output: &FullOutput, part: &str, index: usize) -> usize {
    let mut shapes = output.shapes.iter();
    let galley = shapes.find_map(|clipped| match &clipped.shape {
        Shape::Text(text) if text.galley.text().contains(part) => Some(text.galley.clone()),
        _ => None,
    });
    galley.map_or(0, |galley| galley.rows[index].glyphs.len())
}

#[test]
fn a_selection_across_rows_is_filled_on_each_and_copied_whole() {
    let mut window = wrapped(&three_lines());
    let output = window.settle();
    let rows = rows_of(&output, "w000");
    let from = pos2(rows[0].min.x + 1.0, rows[0].center().y);
    let to = pos2(rows[2].min.x + 1.0, rows[2].center().y);
    window.send(vec![Event::PointerMoved(from)]);
    window.send(vec![press(from, true)]);
    window.send(vec![Event::PointerMoved(to)]);
    window.act(vec![press(to, false)]);
    let line_start = "short\n".len();
    let chars = output_row_chars(&output, "w000", 0) + output_row_chars(&output, "w000", 1);
    let expected = (line_start as u64, (line_start + chars) as u64);
    assert_eq!(selected(&mut window), Some(expected));

    let output = window.settle();
    let filled: Vec<Rect> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(shape) if shape.fill == NEUTRAL_VIOLET.selection => Some(shape.rect),
            _ => None,
        })
        .collect();
    for row in &rows[..2] {
        let on_row = filled
            .iter()
            .any(|fill| fill.intersects(*row) && fill.width() > 20.0);
        assert!(on_row, "{row:?} is not filled: {filled:?}");
    }
    let copied = crate::selecting::copied(&mut window);
    assert_eq!(copied, long_line()[..chars]);
}

#[test]
fn the_current_match_is_framed_on_the_row_it_is_on() {
    let mut window = wrapped(&three_lines());
    search(&mut window, "w055");
    let output = window.settle();
    let rows = rows_of(&output, "w000");
    let row = rows.iter().position(|row| {
        let frames = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Rect(shape) if shape.stroke.color == NEUTRAL_VIOLET.accent => {
                    Some(shape.rect)
                }
                _ => None,
            });
        let mut frames = frames;
        frames.any(|frame| frame.width() < 80.0 && row.contains(frame.center()))
    });
    assert_eq!(row, Some(rows.len() - 1), "the match is on the last row");
    // The match is marked in the text itself too.
    let mut shapes = output.shapes.iter();
    let marked = shapes.any(|clipped| match &clipped.shape {
        Shape::Text(text) => text.galley.job.sections.iter().any(|section| {
            let range = section.byte_range.start.0..section.byte_range.end.0;
            section.format.background == NEUTRAL_VIOLET.search_match
                && text.galley.job.text.get(range) == Some("w055")
        }),
        _ => false,
    });
    assert!(marked);
}

#[test]
fn a_click_on_the_numbers_beside_a_lower_row_sets_that_lines_bookmark() {
    let mut window = wrapped(&three_lines());
    let output = window.settle();
    let rows = rows_of(&output, "w000");
    let number = number_of(&output, 2);
    click(&mut window, pos2(number.center().x, rows[2].center().y));
    let view = window.main.workbench_mut().view();
    let marked: Vec<u64> = view.map_or_else(Vec::new, |view| {
        let bookmarks = view.bookmarks.iter();
        bookmarks.map(|one| one.bookmark.offset.get()).collect()
    });
    assert_eq!(marked, ["short\n".len() as u64]);
}

#[test]
fn wrapping_off_again_brings_back_one_row_per_line() {
    let mut window = wrapped(&three_lines());
    wrap_on(&mut window);
    assert!(!window.main.log().reader().wraps());
    let output = window.settle();
    assert_eq!(rows_of(&output, "w000").len(), 1);
}

/// Fitting the rows to the view comes to rest: no frame is asked for once
/// nothing changes.
#[test]
fn a_wrapped_file_that_fits_lets_the_window_rest() {
    for end in [false, true] {
        let mut window = wrapped(&three_lines());
        if end {
            window.act(vec![key_with(Key::End, CTRL)]);
        }
        window.settle();
        let output = window.send(Vec::new());
        let root = output.viewport_output.get(&ViewportId::ROOT);
        let delay = root.map(|viewport| viewport.repaint_delay);
        assert_ne!(delay, Some(Duration::ZERO), "end: {end}");
    }
}

#[test]
fn paused_at_the_end_the_last_line_stays_when_rows_grow() {
    let mut window = wrapped(&long_lines(500));
    window.act(vec![key_with(Key::End, CTRL)]);
    if window.text().contains("Following") {
        crate::tabs::click_on(&mut window, "Following", 0);
    }
    assert!(!window.text().contains("Following"), "paused");
    // Larger text: each line takes more rows, and fewer lines fit.
    window.act(vec![key_with(Key::Plus, CTRL); 6]);
    let output = window.settle();
    assert_eq!(numbers(&output).last(), Some(&500));
}

#[test]
fn a_match_far_below_comes_into_view() {
    let mut window = wrapped(&long_lines(1_000));
    search(&mut window, "L700 ");
    let output = window.settle();
    let shown = numbers(&output);
    assert!(shown.contains(&700), "{shown:?}");
    let rows = rows_of(&output, "L700 ");
    let bottom = rows.last().map_or(0.0, |row| row.max.y);
    assert!(bottom <= log_bottom(&window), "{bottom}");
}

#[test]
fn moving_the_caret_down_past_the_last_line_in_view_scrolls_to_it() {
    let mut window = wrapped(&long_lines(200));
    let output = window.settle();
    let shown = numbers(&output);
    let last = *shown.last().unwrap_or(&1);
    let rows = rows_of(&output, "L1 ");
    click(&mut window, pos2(rows[0].min.x + 1.0, rows[0].center().y));
    for _ in 0..shown.len() {
        window.act(vec![key_with(Key::ArrowDown, CTRL)]);
    }
    let output = window.settle();
    let now = numbers(&output);
    assert!(now.contains(&(last + 1)), "{now:?} after {shown:?}");
    let rows = rows_of(&output, &format!("L{} ", last + 1));
    let bottom = rows.last().map_or(0.0, |row| row.max.y);
    assert!(bottom <= log_bottom(&window), "{bottom}");
}
