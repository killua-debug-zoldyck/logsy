//! The search bar, the marks in the log and the list of results. Where
//! the bar is and what its keys do since it is docked: `search_dock`.

use eframe::egui::accesskit::Role;
use eframe::egui::text::LayoutJob;
use eframe::egui::{Event, FullOutput, Key, Modifiers, Rect, Shape, pos2};
use logsy_app::ui::{NEUTRAL_VIOLET, sizes};
use logsy_app::{SearchLimits, WorkbenchConfig};
use logsy_search::{ResultCap, SearchConfig};

use crate::live::{append, wait_for};
use crate::log_window::{Window, key, key_with, press, wheel};
use crate::support::{must, rotate, texts};
use crate::tabs::{click_named, click_on};

const CTRL: Modifiers = Modifiers::CTRL;
const SHIFT: Modifiers = Modifiers::SHIFT;

/// `count` lines; each tenth ends with a hit.
fn hits(count: usize) -> Vec<u8> {
    (1..=count)
        .flat_map(|line| {
            let hit = if line % 10 == 0 { " hit" } else { "" };
            format!("line {line}{hit}\n").into_bytes()
        })
        .collect()
}

fn window_with(limits: SearchLimits, contents: &[u8]) -> Window {
    let config = WorkbenchConfig {
        search: limits,
        ..WorkbenchConfig::default()
    };
    Window::with_config(config).then_showing(contents)
}

/// Goes to the field and enters `text`, without Enter.
pub fn enter(window: &mut Window, text: &str) {
    window.act(vec![key_with(Key::F, CTRL)]);
    window.act(vec![Event::Text(text.to_owned())]);
}

pub fn search(window: &mut Window, text: &str) {
    enter(window, text);
    window.act(vec![key(Key::Enter)]);
}

fn assert_says(window: &mut Window, expected: &str) {
    let text = window.text();
    assert!(text.contains(expected), "{expected:?} is not in {text}");
}

/// The selected bytes.
fn selected(window: &mut Window) -> Option<(u64, u64)> {
    let selection = window.main.workbench_mut().view()?.selection()?;
    Some((selection.start().get(), selection.end().get()))
}

/// The line of the current match.
fn current(window: &Window) -> Option<u64> {
    let search = window.main.workbench().active_search()?;
    Some(search.current()?.line_number)
}

/// The log area is above the search bar, which is above the list of results.
pub fn is_in_log(output: &FullOutput, rect: Rect) -> bool {
    let bar = texts(output).into_iter().find(|(_, text)| text == "Aa");
    bar.is_none_or(|(place, _)| rect.max.y < place.min.y)
}

/// The laid out texts with the parts that are marked as a match: in the log,
/// or in the list.
fn marked(output: &FullOutput, in_log: bool) -> Vec<(String, Vec<String>)> {
    let parts = |job: &LayoutJob| {
        let sections = job.sections.iter();
        let marked =
            sections.filter(|section| section.format.background == NEUTRAL_VIOLET.search_match);
        marked
            .map(|section| {
                assert_eq!(section.format.color, NEUTRAL_VIOLET.primary_text);
                job.text[section.byte_range.start.0..section.byte_range.end.0].to_owned()
            })
            .collect::<Vec<_>>()
    };
    let shapes = output.shapes.iter();
    let found = shapes.filter_map(|clipped| match &clipped.shape {
        Shape::Text(text) => {
            let place = Rect::from_min_size(text.pos, text.galley.size());
            let marks = parts(&text.galley.job);
            (!marks.is_empty() && is_in_log(output, place) == in_log)
                .then(|| (text.galley.text().to_owned(), marks))
        }
        _ => None,
    });
    found.collect()
}

/// Where the bars above the log end.
const BARS: f32 = 60.0;

/// The frames around a current match.
fn frames(output: &FullOutput) -> Vec<Rect> {
    let shapes = output.shapes.iter();
    let frames = shapes.filter_map(|clipped| match &clipped.shape {
        Shape::Rect(shape)
            if shape.stroke.color == NEUTRAL_VIOLET.accent
                && shape.stroke.width >= sizes::FOCUS_LINE
                && shape.rect.height() < 25.0
                && shape.rect.min.x > 50.0
                && clipped.clip_rect.intersects(shape.rect)
                && shape.rect.min.y > BARS =>
        {
            Some(shape.rect)
        }
        _ => None,
    });
    frames.filter(|rect| is_in_log(output, *rect)).collect()
}

#[test]
fn ctrl_f_and_enter_find_mark_and_count() {
    let mut window = Window::showing(b"first\na hit\nhit or hit\n");
    search(&mut window, "hit");
    assert_says(&mut window, "Match 1 of 3");
    assert_eq!(current(&window), Some(2));
    let output = window.settle();
    let expected = [("a hit", vec!["hit"]), ("hit or hit", vec!["hit", "hit"])];
    let log = marked(&output, true);
    let log: Vec<_> = log
        .iter()
        .map(|(line, marks)| (line.as_str(), marks.iter().map(String::as_str).collect()))
        .collect();
    assert_eq!(log, expected);
    assert_eq!(frames(&output).len(), 1, "only the current one");
}

#[test]
fn enter_and_f3_go_on_and_back() {
    let mut window = Window::showing(&hits(1_000));
    search(&mut window, "hit");
    for (pressed, line, says) in [
        (key(Key::Enter), 20, "Match 2 of 100"),
        (key(Key::F3), 30, "Match 3 of 100"),
        (key_with(Key::Enter, SHIFT), 20, "Match 2 of 100"),
        (key_with(Key::F3, SHIFT), 10, "Match 1 of 100"),
        (key(Key::Enter), 20, "Match 2 of 100"),
        (key_with(Key::Enter, SHIFT), 10, "Match 1 of 100"),
        (key_with(Key::Enter, SHIFT), 1_000, "this is the last one"),
        (key(Key::Enter), 10, "this is the first one"),
    ] {
        window.act(vec![pressed]);
        assert_eq!(current(&window), Some(line));
        assert_says(&mut window, says);
    }
    click_named(&mut window, "Next match");
    assert_eq!(current(&window), Some(20));
    click_named(&mut window, "Previous match");
    assert_eq!(current(&window), Some(10));
}

#[test]
fn f3_steps_while_the_log_has_the_keyboard() {
    let mut window = Window::showing(&hits(1_000));
    search(&mut window, "hit");
    window.act(vec![press(pos2(300.0, 250.0), true)]);
    window.act(vec![press(pos2(300.0, 250.0), false)]);
    window.act(vec![key(Key::Home)]);
    window.act(vec![key(Key::F3)]);
    let first = current(&window);
    window.act(vec![key(Key::F3)]);
    assert_eq!(current(&window), first.map(|line| line + 10));
    // The log still has it: End scrolls.
    let shown = window.act(vec![key(Key::End)]);
    assert!(shown.iter().any(|row| row.0 == 1_000));
}

#[test]
fn another_text_is_searched_and_typing_replaces_the_old_one() {
    let mut window = Window::showing(&hits(1_000));
    search(&mut window, "hit");
    search(&mut window, "line 77");
    let search = window.main.workbench().active_search();
    let searched = search.map(|search| search.input().text.clone());
    assert_eq!(searched.as_deref(), Some("line 77"));
    assert_says(&mut window, "Match 1 of 11");
}

#[test]
fn the_options_are_switched_on_screen() {
    let mut window = Window::showing(b"Hit hits hit h.t\n");
    search(&mut window, "hit");
    assert_says(&mut window, "Match 1 of 2");
    click_on(&mut window, "ab|", 0);
    click_on(&mut window, "Search", 1);
    assert_says(&mut window, "1 match");
    click_on(&mut window, "Aa", 0);
    click_on(&mut window, "Search", 1);
    assert_says(&mut window, "Match 1 of 2");
    // Regular expressions have their own sign for a word, so it is off.
    click_on(&mut window, ".*", 0);
    click_on(&mut window, "Search", 1);
    assert_says(&mut window, "Match 1 of 3");
    search(&mut window, "h.t");
    assert_says(&mut window, "Match 1 of 4");
}

#[test]
fn a_wrong_pattern_shows_its_reason_and_where() {
    let mut window = Window::showing(&hits(10));
    enter(&mut window, "a(b");
    click_on(&mut window, ".*", 0);
    click_on(&mut window, "Search", 1);
    assert_says(&mut window, "unclosed group");
    assert_eq!(selected(&mut window), None);
    // Nothing entered is said as well.
    let mut window = Window::showing(&hits(10));
    window.act(vec![key_with(Key::F, CTRL)]);
    window.act(vec![key(Key::Enter)]);
    assert_says(&mut window, "empty");
}

#[test]
fn escape_ends_the_search_and_gives_the_log_the_keyboard() {
    let mut window = Window::showing(&hits(1_000));
    search(&mut window, "hit");
    let place = selected(&mut window);
    assert!(place.is_some());
    window.act(vec![key(Key::Escape)]);
    let output = window.settle();
    assert!(window.main.workbench().active_search().is_none());
    assert!(marked(&output, true).is_empty());
    assert!(marked(&output, false).is_empty(), "the list is empty");
    // The bar stays, with what was searched.
    let drawn = texts(&output);
    assert!(drawn.iter().any(|(_, text)| text == "hit"));
    assert_eq!(selected(&mut window), place, "the place stays");
    let shown = window.act(vec![key(Key::End)]);
    assert_eq!(shown.last().map(|row| row.0), Some(1_000));
}

#[test]
fn f3_after_closing_searches_the_same_again() {
    let mut window = Window::showing(&hits(1_000));
    search(&mut window, "hit");
    window.act(vec![key(Key::Escape)]);
    window.act(vec![key(Key::Home)]);
    window.act(vec![key(Key::F3)]);
    assert_says(&mut window, "of 100");
    let search = window.main.workbench().active_search();
    assert_eq!(search.map(|one| one.input().text.as_str()), Some("hit"));
}

#[test]
fn the_keys_of_the_search_do_nothing_without_a_file() {
    let mut window = Window::new();
    for pressed in [
        key_with(Key::F, CTRL),
        key(Key::F3),
        key_with(Key::F3, SHIFT),
    ] {
        window.act(vec![pressed]);
        assert!(!window.text().contains("Aa"), "there is no search bar");
    }
}

#[test]
fn the_list_shows_lines_and_a_click_goes_there() {
    let mut window = Window::showing(&hits(1_000));
    search(&mut window, "hit");
    let output = window.settle();
    let list = marked(&output, false);
    assert_eq!(list[0], ("line 10 hit".to_owned(), vec!["hit".to_owned()]));
    assert_eq!(list[4].0, "line 50 hit");
    let place = texts(&output)
        .into_iter()
        .rfind(|(_, text)| text == "line 50 hit");
    let at = match place {
        Some((rect, _)) => rect.center(),
        None => panic!("line 50 is not in the list"),
    };
    window.act(vec![Event::PointerMoved(at)]);
    window.act(vec![press(at, true)]);
    window.act(vec![press(at, false)]);
    assert_eq!(current(&window), Some(50));
    assert_says(&mut window, "Match 5 of 100");
}

#[test]
fn the_list_works_with_the_keyboard_alone() {
    let mut window = Window::showing(&hits(1_000));
    window.ctx.enable_accesskit();
    search(&mut window, "hit");
    let is_in_list = |window: &mut Window| {
        let output = window.settle();
        let tree = output.platform_output.accesskit_update.clone();
        tree.is_some_and(|tree| {
            let focus = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
            // Not the tab of the same name.
            focus.is_some_and(|(_, node)| {
                node.label() == Some("Matches") && node.role() == Role::ListBox
            })
        })
    };
    let mut pressed = 0;
    while !is_in_list(&mut window) {
        window.send(vec![key(Key::Tab)]);
        pressed += 1;
        assert!(pressed < 40, "Tab never reaches the list");
    }
    for moved in [Key::ArrowDown, Key::ArrowDown, Key::ArrowUp] {
        window.act(vec![key(moved)]);
    }
    assert_eq!(current(&window), Some(10), "moving the mark goes nowhere");
    window.act(vec![key(Key::Enter)]);
    assert_eq!(current(&window), Some(20));
    window.act(vec![key(Key::End), key(Key::Enter)]);
    assert_eq!(current(&window), Some(1_000));
    window.act(vec![key(Key::Home), key(Key::PageDown), key(Key::Enter)]);
    let after_a_page = current(&window);
    assert!(
        after_a_page > Some(30) && after_a_page < Some(200),
        "{after_a_page:?}"
    );
    assert!(is_in_list(&mut window), "the list keeps the keyboard");
    window.act(vec![key(Key::Escape)]);
    assert!(window.main.workbench().active_search().is_none());
    let shown = window.act(vec![key(Key::Home)]);
    assert_eq!(shown[0].0, 1, "the log has the keyboard");
}

#[test]
fn a_long_list_draws_only_what_is_in_view_and_scrolls_by_the_wheel() {
    let count = |lines: usize| {
        let mut window = Window::showing(&hits(lines));
        search(&mut window, "hit");
        (texts(&window.settle()).len(), window)
    };
    let (few, _) = count(2_000);
    let (many, mut window) = count(200_000);
    assert_eq!(few, many);
    let heading = texts(&window.settle())
        .into_iter()
        .find(|(_, text)| text == "Matches");
    let top = heading.map_or(0.0, |(rect, _)| rect.max.y);
    let mut events = wheel(-1.0, Modifiers::NONE);
    events[0] = Event::PointerMoved(pos2(400.0, top + 50.0));
    window.act(events);
    let list = marked(&window.settle(), false);
    assert_eq!(list[0].0, "line 40 hit", "three rows for a notch");
}

#[test]
fn the_list_follows_the_current_match() {
    let mut window = Window::showing(&hits(1_000));
    search(&mut window, "hit");
    window.act(vec![key_with(Key::Enter, SHIFT)]);
    let list = marked(&window.settle(), false);
    assert_eq!(list.last().map(|row| row.0.as_str()), Some("line 1000 hit"));
}

#[test]
fn a_match_far_to_the_right_comes_into_view() {
    let line = format!("{}hit{}\n", "x".repeat(700), "y".repeat(700));
    let mut window = Window::showing(line.as_bytes());
    search(&mut window, "hit");
    let output = window.settle();
    assert_eq!(marked(&output, true).len(), 1, "it is not in view");
    let frames = frames(&output);
    assert_eq!(frames.len(), 1);
    assert!(frames[0].min.x > 50.0 && frames[0].max.x < 1_000.0);
    // Then the user decides again.
    window.act(vec![key(Key::Escape)]);
    let shown = window.act(vec![key(Key::ArrowLeft); 100]);
    assert!(!shown[0].1.contains("hit"));
}

#[test]
fn a_level_in_a_match_is_readable() {
    let mut window = Window::showing(b"12:00 [ERROR] x\n");
    // `marked` checks the colour of every marked part.
    search(&mut window, "[ERROR");
    let log = marked(&window.settle(), true);
    let parts = log.iter().map(|(_, parts)| parts.concat());
    assert_eq!(parts.collect::<Vec<_>>(), ["[ERROR"]);
}

#[test]
fn the_current_match_is_not_hidden_below_a_selection() {
    let mut window = Window::showing(b"a hit\n");
    search(&mut window, "hit");
    let selection_rects = |output: &FullOutput| {
        let shapes = output.shapes.iter();
        let selected = shapes.filter(|clipped| {
            matches!(&clipped.shape, Shape::Rect(shape)
                if shape.fill == NEUTRAL_VIOLET.selection
                    && shape.rect.height() < 20.0
                    && shape.rect.min.x > 50.0
                    && shape.rect.max.x < 120.0)
        });
        selected.count()
    };
    let output = window.settle();
    assert_eq!(selection_rects(&output), 0);
    assert_eq!(frames(&output).len(), 1);
}

#[test]
fn what_is_missing_is_said() {
    let limits = SearchLimits {
        cap: must(ResultCap::new(5)),
        reading: must(SearchConfig::new(1_024, 20_000)),
        ..SearchLimits::default()
    };
    let mut contents = hits(100);
    contents.extend([b'x'; 30_000]);
    contents.extend(b"\n");
    let mut window = window_with(limits, &contents);
    search(&mut window, "hit");
    assert_says(&mut window, "Showing 5 of 10 matches");
    assert_says(&mut window, "1 line is too long to search");
    window.act(vec![key(Key::Enter); 1]);
    for _ in 0..5 {
        window.act(vec![key(Key::Enter)]);
    }
    assert_says(&mut window, "not every match of the file is in the list");
}

#[test]
fn a_match_that_is_not_shown_is_said() {
    let line = format!("{}hit\n", "x".repeat(50_000));
    let mut window = Window::showing(line.as_bytes());
    search(&mut window, "hit");
    assert_says(&mut window, "not shown, at byte offset 50,000");
}

#[test]
fn a_file_that_grew_or_rotated_is_said() {
    let mut window = Window::showing(&hits(100));
    search(&mut window, "hit");
    append(&window, b"one more hit\n");
    wait_for(&mut window, "were written since");
    assert_says(&mut window, "Match 1 of 10");
    click_on(&mut window, "Search", 1);
    assert_says(&mut window, "of 11");

    let path = window.folder.0.join("app.log");
    rotate(&path, hits(1_000));
    wait_for(&mut window, "These results are from the old one");
    let output = window.settle();
    assert!(marked(&output, true).is_empty(), "nothing is marked");
    // The same text is searched in the new file then.
    window.act(vec![key(Key::F3)]);
    assert_says(&mut window, "of 100");
}

#[test]
fn another_tab_shows_no_results_of_this_one() {
    let mut window = Window::showing(&hits(100));
    search(&mut window, "hit");
    let other = window.log("other.log", &hits(50));
    window.main.open(&[other]);
    let output = window.settle();
    assert!(marked(&output, true).is_empty());
    assert_says(&mut window, "The last search was in app.log.");
    window.act(vec![key(Key::F3)]);
    assert_says(&mut window, "of 5");
}

#[test]
fn a_running_search_shows_its_progress_and_stops() {
    let limits = SearchLimits {
        reading: must(SearchConfig::new(1, 1_000)),
        ..SearchLimits::default()
    };
    let mut contents = b"a hit\n".to_vec();
    contents.extend(b"line\n".repeat(4_000_000));
    let mut window = window_with(limits, &contents);
    window.ctx.enable_accesskit();
    // Search and Stop take one slot, so that nothing beside it moves.
    let slot = |window: &mut Window, name: &str| {
        let tree = crate::accessible::Tree::of(&window.send(Vec::new()));
        let buttons = tree.all(Role::Button);
        let button = buttons
            .iter()
            .find(|node| crate::accessible::name(node) == name);
        button
            .and_then(|node| node.bounds())
            .map(|bounds| bounds.x1 - bounds.x0)
    };
    let search_width = slot(&mut window, "Search");
    enter(&mut window, "hit");
    window.send(vec![key(Key::Enter)]);
    wait_for(&mut window, "1 match so far");
    wait_for(&mut window, "Searching, ");
    assert!(search_width.is_some());
    assert_eq!(slot(&mut window, "Stop"), search_width);
    let place = |window: &mut Window, text: &str| {
        let drawn = texts(&window.send(Vec::new()));
        let found = drawn.iter().find(|(_, drawn)| drawn == text);
        found.map(|(rect, _)| rect.center())
    };
    let Some(stop) = place(&mut window, "Stop") else {
        panic!("there is no way to stop it");
    };
    window.send(vec![Event::PointerMoved(stop)]);
    window.send(vec![press(stop, true)]);
    window.send(vec![press(stop, false)]);
    wait_for(&mut window, "Stopped at ");
    assert_says(&mut window, "1 match");
    assert!(place(&mut window, "Stop").is_none());
}

#[test]
fn a_window_with_results_is_idle() {
    let mut window = Window::showing(&hits(1_000));
    search(&mut window, "hit");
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
fn hostile_text_is_safe_in_the_list() {
    let mut window = Window::showing("a\u{202e}hit\x1b[2J\n".as_bytes());
    search(&mut window, "hit");
    let list = marked(&window.settle(), false);
    assert_eq!(list[0].0, "aU+202EhitESC[2J");
    assert_eq!(list[0].1, ["hit"]);
}

/// How high the list of results is, by its heading.
fn list_height(window: &mut Window) -> f32 {
    let drawn = texts(&window.settle());
    let heading = drawn.iter().find(|(_, text)| text == "Matches");
    700.0 - heading.map_or(700.0, |(rect, _)| rect.min.y)
}

#[test]
fn the_height_of_the_list_is_changed_with_the_mouse_and_within_bounds() {
    let mut window = Window::showing(&hits(1_000));
    search(&mut window, "hit");
    let before = list_height(&mut window);
    let drag = |window: &mut Window, by: f32| {
        let edge = 700.0 - list_height(window) - 4.0;
        let at = |y: f32| pos2(500.0, y);
        window.act(vec![Event::PointerMoved(at(edge))]);
        window.act(vec![press(at(edge), true)]);
        window.act(vec![Event::PointerMoved(at(edge + by / 2.0))]);
        window.act(vec![Event::PointerMoved(at(edge + by))]);
        window.act(vec![press(at(edge + by), false)]);
        list_height(window)
    };
    let higher = drag(&mut window, -60.0);
    assert!((higher - before - 60.0).abs() < 2.0, "{before} {higher}");
    let least = drag(&mut window, 600.0);
    assert!(least > 60.0 && least < before, "{least}");
    let most = drag(&mut window, -600.0);
    assert!(most > higher && most < 560.0, "{most}");
}

#[test]
fn the_height_of_the_list_is_changed_with_keys() {
    let mut window = Window::showing(&hits(1_000));
    window.ctx.enable_accesskit();
    search(&mut window, "hit");
    let before = list_height(&mut window);
    let edge = eframe::egui::Id::unique("edge of the list");
    window.ctx.memory_mut(|memory| memory.request_focus(edge));
    window.settle();
    window.act(vec![key(Key::ArrowUp)]);
    window.act(vec![key(Key::ArrowUp)]);
    assert_eq!(list_height(&mut window), before + 2.0 * sizes::LIST_ROW);
    window.act(vec![key(Key::ArrowDown)]);
    assert_eq!(list_height(&mut window), before + sizes::LIST_ROW);
}

#[test]
fn results_of_an_old_file_that_were_not_read_say_so() {
    let mut window = Window::showing(&hits(10_000));
    search(&mut window, "hit");
    let path = window.folder.0.join("app.log");
    rotate(&path, "new\n");
    wait_for(&mut window, "These results are from the old one");
    let mut events = wheel(-50.0, Modifiers::NONE);
    events[0] = Event::PointerMoved(pos2(400.0, 600.0));
    window.act(events);
    assert_says(&mut window, "from the old file");
}

#[test]
fn an_empty_match_has_no_frame() {
    let mut window = Window::showing(b"first\nsecond\n");
    enter(&mut window, "$");
    click_on(&mut window, ".*", 0);
    click_on(&mut window, "Search", 1);
    assert_says(&mut window, "Match 1 of 2");
    assert!(frames(&window.settle()).is_empty());
}

#[test]
fn columns_do_not_move_after_the_user_went_elsewhere() {
    let mut contents = b"hit\n".to_vec();
    contents.extend(b"line\n".repeat(5_000));
    contents.extend([b'x'; 700]);
    contents.extend(b" hit\n");
    let mut window = Window::showing(&contents);
    search(&mut window, "hit");
    window.act(vec![key(Key::Escape)]);
    search(&mut window, "hit");
    click_on(&mut window, "Follow", 0);
    window.act(vec![press(pos2(300.0, 300.0), true)]);
    window.act(vec![press(pos2(300.0, 300.0), false)]);
    // The view is sent to the last line, and the user goes to the first one
    // before it is there.
    window.main.workbench_mut().go_to_result(1);
    window.act(vec![key(Key::Home)]);
    let shown = window.act(vec![key(Key::End)]);
    let last = shown.iter().find(|row| row.0 == 5_002);
    assert!(last.is_some_and(|row| row.1.starts_with("xxx") && !row.1.contains("hit")));
}

#[test]
fn rows_that_are_left_for_the_next_frame_ask_for_it() {
    let line = format!("{}\n", "x".repeat(16_000));
    let mut window = Window::showing(line.repeat(200).as_bytes());
    window.act(wheel(-4.0, CTRL));
    search(&mut window, "nowhere");
    let wants_more = |window: &mut Window| {
        let output = window.send(Vec::new());
        let mut views = output.viewport_output.values();
        views.any(|view| view.repaint_delay.is_zero())
    };
    // egui wakes a window for tooltips for a while after the wheel turned.
    for _ in 0..100 {
        wants_more(&mut window);
    }
    assert!(!wants_more(&mut window), "everything is marked");
    if let Some(mut view) = window.main.workbench_mut().view() {
        view.rows.scroll_pages(1);
        view.moved(true);
    }
    // The rows may have to be read first.
    let mut frames = 0;
    while !wants_more(&mut window) {
        frames += 1;
        assert!(frames < 500, "it never asks");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    for _ in 0..10 {
        wants_more(&mut window);
    }
    let more = wants_more(&mut window);
    assert!(!more, "{:?}", window.ctx.repaint_causes());
}
