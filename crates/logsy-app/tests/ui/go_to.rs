//! The dialog that goes to a line or a byte offset.

use std::time::{Duration, Instant};

use eframe::egui::{Event, Key, Modifiers};

use logsy_app::{GoTo, TabContent};

use crate::log_window::{Window, key, key_with, lines, rows};
use crate::tabs::click_on;

fn ask(window: &mut Window, text: &str) -> Vec<(u64, String)> {
    window.act(vec![key_with(Key::G, Modifiers::CTRL)]);
    window.act(vec![Event::Text(text.to_owned())]);
    window.act(vec![key(Key::Enter)])
}

#[test]
fn a_line_is_found_marked_and_the_dialog_closes() {
    let mut window = Window::showing(&lines(10_000));
    let shown = ask(&mut window, "5,432");
    assert_eq!(shown[0], (5_432, "line 5432".to_owned()));
    let text = window.text();
    assert!(!text.contains("Byte offset"), "it is still open: {text}");
    // The keyboard is back in the log, at that line.
    window.act(vec![key_with(Key::End, Modifiers::SHIFT)]);
    let view = window.main.workbench_mut().view();
    let selection = view.and_then(|view| view.selection());
    assert_eq!(
        selection.map(|one| one.end().get() - one.start().get()),
        Some(9)
    );
}

#[test]
fn the_last_line_is_shown_at_the_bottom() {
    let mut window = Window::showing(&lines(10_000));
    let shown = ask(&mut window, "10000");
    assert_eq!(shown.last().map(|row| row.0), Some(10_000));
    assert!(shown.len() > 10);
    window.act(vec![key_with(Key::End, Modifiers::SHIFT)]);
    let view = window.main.workbench_mut().view();
    let selection = view.and_then(|view| view.selection());
    let selected = selection.map(|one| (one.start().get(), one.end().get()));
    let len = lines(10_000).len() as u64;
    assert_eq!(selected, Some((len - 11, len - 1)), "from that line");
}

#[test]
fn an_answer_does_not_move_a_tab_that_did_not_ask() {
    let mut window = Window::showing(&lines(1_000));
    let other = window.log("other.log", &lines(1_000));
    window.main.open(&[other]);
    window.settle();
    window.act(vec![key(Key::Home)]);
    // The answer comes after the other tab is shown, or is there already.
    for answered in [Duration::ZERO, Duration::from_millis(100)] {
        let workbench = window.main.workbench_mut();
        workbench.go_to(GoTo::Line(500));
        std::thread::sleep(answered);
        let tabs = workbench.session().tabs();
        let hidden = tabs
            .iter()
            .find(|tab| Some(tab.id()) != workbench.session().active());
        let hidden = hidden.map(|tab| tab.id());
        if let Some(hidden) = hidden {
            workbench.session_mut().activate(hidden);
        }
        let started = Instant::now();
        let went = loop {
            window.send(Vec::new());
            if let Some(went) = window.main.workbench_mut().take_went() {
                break went;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "no answer");
            std::thread::sleep(Duration::from_millis(1));
        };
        assert!(went.is_err_and(|reason| reason.contains("another file")));
        assert_eq!(rows(&window.settle())[0].0, 1);
    }
}

#[test]
fn a_byte_offset_leads_to_its_line() {
    let mut window = Window::showing(&lines(10_000));
    window.act(vec![key_with(Key::G, Modifiers::CTRL)]);
    click_on(&mut window, "Byte offset", 0);
    click_on(&mut window, "Byte offset, from 0", 0);
    window.act(vec![Event::Text("7003".to_owned())]);
    let shown = window.act(vec![key(Key::Enter)]);
    let before: usize = (1..shown[0].0)
        .map(|line| format!("line {line}\n").len())
        .sum();
    assert!(before <= 7003 && 7003 < before + shown[0].1.len() + 1);
}

#[test]
fn what_cannot_be_reached_is_explained_and_the_dialog_stays() {
    let mut window = Window::showing(&lines(100));
    for (asked, reason) in [
        ("0", "The first line is line 1"),
        ("101", "The last line of the file is 100"),
        ("many", "Enter a whole number"),
    ] {
        let shown = ask(&mut window, asked);
        assert_eq!(shown[0].0, 1, "it stays where it was");
        let text = window.text();
        assert!(text.contains(reason), "{reason} is not in {text}");
        window.act(vec![key(Key::Escape)]);
        assert!(!window.text().contains(reason), "Escape closes it");
    }
    window.act(vec![key_with(Key::G, Modifiers::CTRL)]);
    click_on(&mut window, "Cancel", 0);
    assert!(!window.text().contains("Line number"));
}

#[test]
fn it_needs_an_open_file() {
    let mut window = Window::new();
    window.act(vec![key_with(Key::G, Modifiers::CTRL)]);
    assert!(!window.text().contains("Line number"));
}

#[test]
fn going_somewhere_pauses() {
    let mut window = Window::new();
    let path = window.log("app.log", &lines(500));
    window.main.open(&[path]);
    window.settle();
    assert!(window.text().contains("Following"));
    ask(&mut window, "5");
    assert!(!window.text().contains("Following"));
}

#[test]
fn shortcuts_do_nothing_behind_the_dialog_and_it_keeps_the_keyboard() {
    let mut window = Window::showing(&lines(100));
    window.act(vec![key_with(Key::G, Modifiers::CTRL)]);
    let before = window.text();
    for shortcut in [
        key_with(Key::W, Modifiers::CTRL),
        key_with(Key::T, Modifiers::CTRL),
        key_with(Key::F, Modifiers::CTRL),
        key_with(Key::B, Modifiers::CTRL),
        key_with(Key::R, Modifiers::CTRL),
        key_with(Key::O, Modifiers::CTRL | Modifiers::SHIFT),
    ] {
        window.act(vec![shortcut]);
    }
    let session = window.main.workbench().session();
    let contents: Vec<_> = session.tabs().iter().map(|tab| tab.content()).collect();
    assert!(
        matches!(contents[..], [TabContent::Source(_)]),
        "Ctrl+W closed the tab or Ctrl+T added one"
    );
    assert_eq!(window.text(), before, "something opened behind the dialog");
    let shown = ask_more(&mut window, "42");
    assert_eq!(shown[0], (42, "line 42".to_owned()));
}

/// Types into the dialog that is open, and enters it.
fn ask_more(window: &mut Window, text: &str) -> Vec<(u64, String)> {
    window.act(vec![Event::Text(text.to_owned())]);
    window.act(vec![key(Key::Enter)])
}

/// Every framed dialog has a header with a cross that closes it, as Escape
/// does, and a footer on Sidebar with its buttons (UI polish, the dialogs'
/// structure).
#[test]
fn the_cross_in_the_header_closes_the_dialog_without_going() {
    use eframe::egui::Shape;
    let mut window = Window::showing(&lines(200));
    window.act(vec![key_with(Key::G, Modifiers::CTRL)]);
    assert!(window.text().contains("Shows a line or a byte offset"));
    // The footer is a band of Sidebar behind the buttons.
    let output = window.settle();
    let go = crate::support::texts(&output)
        .into_iter()
        .find(|(_, text)| text == "Cancel")
        .expect("Cancel")
        .0;
    let footer = output.shapes.iter().any(|clipped| match &clipped.shape {
        Shape::Rect(shape) => {
            shape.fill == logsy_app::ui::NEUTRAL_VIOLET.sidebar && shape.rect.contains_rect(go)
        }
        _ => false,
    });
    assert!(footer, "no footer band behind the buttons");
    // The title is larger than the fields, so it reads first.
    let title = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == "Go to" => {
                Some(text.galley.job.sections[0].format.font_id.size)
            }
            _ => None,
        })
        .expect("the title");
    assert_eq!(title, logsy_app::ui::sizes::DIALOG_TITLE);
    assert!(title > logsy_app::ui::sizes::INTERFACE_TEXT + 4.0);
    // The numbers of the lines in view: the dialog's own text is no row.
    let numbers = |window: &mut Window| -> Vec<u64> {
        rows(&window.settle())
            .into_iter()
            .map(|row| row.0)
            .collect()
    };
    let before = numbers(&mut window);
    crate::tabs::click_named(&mut window, "Close Go to");
    assert!(!window.text().contains("Shows a line or a byte offset"));
    assert_eq!(numbers(&mut window), before, "it went somewhere");
}

/// The header and the body are one surface: no line between them, and the
/// first field follows the purpose by a part's room, not two (owner: too
/// much room around little).
#[test]
fn the_body_follows_the_header_without_a_line() {
    use eframe::egui::Shape;
    use logsy_app::ui::sizes;
    let mut window = Window::showing(&lines(200));
    window.act(vec![key_with(Key::G, Modifiers::CTRL)]);
    let output = window.settle();
    let drawn = crate::support::texts(&output);
    let at = |name: &str| {
        let found = drawn.iter().find(|(_, text)| text == name);
        found
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("no {name:?}"))
    };
    let purpose = at("Shows a line or a byte offset of the log.");
    // The field comes first; its hint is its text while it is empty.
    let line = at("Line number, from 1");
    let gap = line.min.y - purpose.max.y;
    assert!(gap <= sizes::DIALOG_PAD + sizes::SPACE, "{gap}");
    // What the number counts is under the field, a choice made less often.
    assert!(
        at("Line").min.y > line.max.y,
        "the kinds are above the field"
    );
    let lines_between = output.shapes.iter().filter(|clipped| match &clipped.shape {
        Shape::LineSegment { points, .. } => {
            let y = points[0].y;
            points[0].y == points[1].y && purpose.max.y < y && y < line.min.y
        }
        _ => false,
    });
    assert_eq!(lines_between.count(), 0);
}
