//! The setup drawer of one source: profile cards with what each places on
//! the timeline, a live sample, the time zone when it is needed, Apply and
//! the keys (UI redesign phase 5).

use eframe::egui::{Event, Key, Modifiers, Pos2, Rect, vec2};
use logsy_app::ui::sizes;
use logsy_app::{FrequencyStage, PreviewStage, ReadingChoice};
use logsy_parser::BuiltinProfile;

use crate::accessible::Tree;
use crate::log_window::{Window, key, key_with};
use crate::setup_support::{
    card, click_card, drawer_heading, open_drawer, open_drawer_from_table, profile_of,
    sidebar_entry, web_log,
};
use crate::timeline_room::{focus_is_seen, focused};
use crate::timeline_support::{choose, click, open, says};

const UTC: &str = "Generic timestamped text, UTC";
const GENERIC: &str = "Generic timestamped text";
const ISO: &str = "Generic ISO 8601 text";
const NO_ZONE: &str =
    "its times have no offset; enter a time zone such as UTC, Europe/Berlin or +05:30";

/// A window with `web.log` in the owner's format, `after_time` after each
/// time, and its drawer open once the suggestion is there.
fn drawer(count: u32, after_time: &str) -> (Window, logsy_model::SourceId) {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    // High enough for every card, with "Copy" beside each; the smallest
    // window is tested apart.
    window.size = vec2(1200.0, 1800.0);
    let source = open(&mut window, "web.log", &web_log(count, after_time));
    open_drawer(&mut window, "web.log");
    crate::live::wait_for(&mut window, " · Suggested");
    (window, source)
}

/// The name of the profile the sample was read with, once it is read.
fn sampled(window: &mut Window) -> String {
    let started = std::time::Instant::now();
    loop {
        window.settle();
        let preview = window.main.workbench().preview_state();
        if let Some(PreviewStage::Ready(report)) = preview.map(|preview| &preview.stage) {
            return report.preview.name.clone();
        }
        assert!(started.elapsed().as_secs() < 10, "no sample");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn choosing_a_card_reveals_its_zone_without_taking_the_cards_keyboard() {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    open(&mut window, "web.log", &web_log(100, ""));
    open_drawer(&mut window, "web.log");
    crate::live::wait_for(&mut window, " · Suggested");
    click_card(&mut window, GENERIC);
    crate::setup_support::assert_zone_is_visible(&mut window);
    assert!(focused(&window.settle()).starts_with(GENERIC));
    // The keyboard is still on the cards: Down goes to the next shown card
    // (here the folded ones are skipped).
    window.act(vec![key(Key::ArrowDown)]);
    let down = focused(&window.settle());
    assert!(down.starts_with("Don't read this file"), "{down}");
}

#[test]
fn utc_stays_visible_after_preview_and_only_an_accepted_zone_is_confirmed() {
    use eframe::egui::accesskit::Role;
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    open(&mut window, "web.log", &web_log(100, ""));
    open_drawer(&mut window, "web.log");
    crate::live::wait_for(&mut window, " · Suggested");
    click_card(&mut window, GENERIC);
    assert!(!window.text().contains("Times are read as"));
    click(&mut window, "UTC");
    assert_eq!(sampled(&mut window), GENERIC);
    crate::setup_support::assert_zone_is_visible(&mut window);
    let tree = Tree::of(&window.settle());
    let zone = tree
        .all(Role::TextInput)
        .into_iter()
        .find(|node| crate::accessible::name(node) == "Time zone of web.log")
        .expect("the zone field");
    assert_eq!(zone.value(), Some("UTC"));
    says(&mut window, "Times are read as UTC.");
    let zone = window
        .ctx
        .read_response(eframe::egui::Id::unique(("Time zone", "web.log")))
        .expect("the zone field")
        .rect;
    crate::setup_support::click_at(&mut window, zone.center());
    window.act(vec![
        key_with(Key::A, Modifiers::CTRL),
        Event::Text("wrong/zone".to_owned()),
    ]);
    assert!(!window.text().contains("Times are read as"));
    window.act(vec![key_with(Key::A, Modifiers::CTRL), key(Key::Backspace)]);
    assert!(!window.text().contains("Times are read as"));
}

#[test]
fn the_drawer_close_button_is_right_of_its_title_with_the_same_accessible_name() {
    let (mut window, _) = drawer(20, "Z");
    let output = window.settle();
    let drawn = crate::support::texts(&output);
    let title = drawn
        .iter()
        .find(|(_, text)| *text == drawer_heading("web.log"))
        .expect("the drawer title")
        .0;
    let tree = Tree::of(&output);
    let close = tree
        .all(eframe::egui::accesskit::Role::Button)
        .into_iter()
        .find(|node| crate::accessible::name(node) == "Close how web.log is read, without applying")
        .expect("the named Close button")
        .bounds()
        .expect("Close bounds");
    assert!(
        close.x0 > f64::from(title.max.x),
        "Close {close:?}, title {title:?}"
    );
    assert!(close.y0 <= f64::from(title.center().y) && close.y1 >= f64::from(title.center().y));
    // At the right edge of the drawer, where every card's Copy ends, not
    // merely after the title.
    let copy = drawn
        .iter()
        .filter(|(_, text)| *text == "Copy")
        .map(|(rect, _)| rect.max.x)
        .fold(f32::MIN, f32::max);
    assert!(
        close.x1 >= f64::from(copy),
        "Close ends at {}, Copy at {copy}",
        close.x1
    );
}

#[test]
fn no_marked_line_note_is_below_all_sample_buttons() {
    let (mut window, _) = drawer(20, "Z");
    click_card(&mut window, UTC);
    let drawn = crate::support::texts(&window.settle());
    let rect = |label: &str| {
        drawn
            .iter()
            .find(|(_, text)| text == label)
            .unwrap_or_else(|| panic!("missing {label}"))
            .0
    };
    let note = rect("No line is marked.");
    for button in [
        "From the start",
        "From the marked line",
        "Open full preview",
    ] {
        assert!(
            note.min.y > rect(button).max.y,
            "{note:?} beside {button} at {:?}",
            rect(button)
        );
    }
}

#[test]
fn only_no_time_found_card_counts_use_muted_text() {
    let (mut window, _) = drawer(100, "Z");
    for (name, color) in [
        (ISO, logsy_app::ui::NEUTRAL_VIOLET.muted_text),
        (GENERIC, logsy_app::ui::NEUTRAL_VIOLET.secondary_text),
        (UTC, logsy_app::ui::NEUTRAL_VIOLET.secondary_text),
    ] {
        let text = card(&mut window, name);
        let output = window.settle();
        let section = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                eframe::egui::Shape::Text(shape) if shape.galley.text() == text => {
                    shape.galley.job.sections.last()
                }
                _ => None,
            })
            .expect("the card count's text section");
        assert_eq!(section.format.color, color, "{name}");
    }
}

/// Muted text is 3.77:1 on Selection, below AA: a chosen card's quiet
/// count is drawn in Secondary text instead (DESIGN.md).
#[test]
fn a_chosen_card_keeps_its_no_time_found_count_readable() {
    let (mut window, _) = drawer(100, "Z");
    click_card(&mut window, ISO);
    let text = card(&mut window, ISO);
    let output = window.settle();
    let section = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            eframe::egui::Shape::Text(shape) if shape.galley.text() == text => {
                shape.galley.job.sections.last()
            }
            _ => None,
        })
        .expect("the chosen card's count");
    assert_eq!(
        section.format.color,
        logsy_app::ui::NEUTRAL_VIOLET.secondary_text
    );
}

#[test]
fn cards_that_read_no_time_fold_behind_one_button_and_the_others_stay() {
    let (mut window, _) = drawer(150, "Z");
    let shown = |window: &mut Window| -> Vec<String> {
        crate::support::texts(&window.settle())
            .into_iter()
            .map(|(_, text)| text)
            .collect()
    };
    let before = shown(&mut window);
    let first = |texts: &[String], name: &str| {
        texts.iter().any(|text| {
            text.split('\n')
                .next()
                .is_some_and(|line| line.starts_with(name))
        })
    };
    // The suggested card and one that only needs a zone stay; one that
    // reads no time is folded, and the button says how many are.
    assert!(first(&before, UTC) && first(&before, GENERIC));
    assert!(!first(&before, ISO), "{before:?}");
    assert!(first(&before, "Don't read this file"));
    let fold = before
        .iter()
        .find(|text| {
            text.starts_with("Show ") && text.ends_with(" more that read no time in this file")
        })
        .expect("the fold button")
        .clone();
    click(&mut window, &fold);
    let after = shown(&mut window);
    assert!(first(&after, ISO), "{after:?}");
    let hide = after
        .iter()
        .find(|text| text.starts_with("Hide the "))
        .expect("the button hides them again")
        .clone();
    click(&mut window, &hide);
    assert!(!first(&shown(&mut window), ISO));
    // A folded card that is chosen stays in sight when the fold closes.
    click_card(&mut window, ISO);
    let hide = shown(&mut window)
        .into_iter()
        .find(|text| text.starts_with("Hide the "))
        .expect("the hide button");
    click(&mut window, &hide);
    assert!(first(&shown(&mut window), ISO));
}

#[test]
fn each_card_says_how_many_of_the_first_records_it_places_on_the_timeline() {
    let (mut window, _) = drawer(150, "Z");
    let utc = card(&mut window, UTC);
    assert!(utc.starts_with(&format!("{UTC} · Suggested\n")), "{utc}");
    assert!(utc.ends_with("\n100 of 100 on the timeline"), "{utc}");
    let generic = card(&mut window, GENERIC);
    assert!(
        generic.ends_with("\n0 of 100 · 100 need a time zone"),
        "{generic}"
    );
    let iso = card(&mut window, ISO);
    // It finds no time, so it reads the whole start as one record.
    assert!(iso.ends_with(" · no time found"), "{iso}");
    assert!(iso.contains("\n0 of "), "{iso}");
    // Every built-in has a card, and "Don't read this file" ends them.
    for name in [
        "JSON Lines",
        "Log4j",
        "IIS W3C",
        "Nginx error",
        "Don't read this file",
    ] {
        card(&mut window, name);
    }
}

#[test]
fn the_sample_follows_the_chosen_card_and_a_late_answer_is_dropped() {
    let (mut window, _) = drawer(30, "Z");
    // The source has no profile: no card is chosen and nothing is sampled.
    says(&mut window, "No profile is chosen");
    click_card(&mut window, UTC);
    assert_eq!(sampled(&mut window), UTC);
    says(
        &mut window,
        "30 records · 30 on the timeline · 30 with a level · 0 problems",
    );
    click_card(&mut window, GENERIC);
    assert_eq!(sampled(&mut window), GENERIC);
    says(
        &mut window,
        "0 on the timeline · 30 without a place in time",
    );
    // Two choices in a row: only the answer to the second is kept.
    let utc = card(&mut window, UTC);
    let iso = card(&mut window, ISO);
    let at = |window: &mut Window, text: &str| {
        let drawn = crate::support::texts(&window.settle());
        drawn
            .into_iter()
            .find(|(_, one)| one == text)
            .map(|(rect, _)| rect.center())
    };
    let (utc, iso) = (at(&mut window, &utc), at(&mut window, &iso));
    for place in [utc, iso].into_iter().flatten() {
        window.send(vec![Event::PointerMoved(place)]);
        window.send(vec![crate::log_window::press(place, true)]);
        window.send(vec![crate::log_window::press(place, false)]);
    }
    assert_eq!(sampled(&mut window), ISO);
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(sampled(&mut window), ISO);
}

#[test]
fn apply_is_refused_without_a_needed_zone_and_taken_with_utc() {
    let (mut window, source) = drawer(20, "");
    click_card(&mut window, GENERIC);
    says(&mut window, &format!("Before Apply: {NO_ZONE}."));
    click(&mut window, "Apply");
    assert_eq!(profile_of(&window, source), None, "refused");
    click(&mut window, "UTC");
    click(&mut window, "Apply");
    let reading = window.main.workbench().session().sources()[0]
        .reading()
        .clone();
    assert_eq!(reading.time_zone.as_deref(), Some("UTC"));
    assert_eq!(reading.builtin(), Some(BuiltinProfile::GenericText));
    let text = window.text();
    assert!(
        !text.contains(&drawer_heading("web.log")),
        "the drawer closed"
    );
    assert!(sidebar_entry(&mut window, "web.log").is_some());
    says(&mut window, GENERIC);
}

#[test]
fn a_typed_zone_applies_with_enter_and_dont_read_makes_it_text_only() {
    let (mut window, source) = drawer(20, "");
    click_card(&mut window, GENERIC);
    click(&mut window, "Time zone");
    window.act(vec![Event::Text("+05:30".to_owned())]);
    window.act(vec![key(Key::Enter)]);
    let reading = window.main.workbench().session().sources()[0]
        .reading()
        .clone();
    assert_eq!(reading.time_zone.as_deref(), Some("+05:30"));
    open_drawer(&mut window, "web.log");
    click_card(&mut window, "Don't read this file");
    click(&mut window, "Apply");
    assert_eq!(profile_of(&window, source), None);
    says(&mut window, "Text only");
}

#[test]
fn up_down_and_space_choose_a_card_and_escape_closes_without_change() {
    let (mut window, source) = drawer(20, "Z");
    // At first the keyboard is on the suggested card, as no profile is
    // chosen yet.
    let first = focused(&window.settle());
    assert!(first.starts_with(UTC), "{first}");
    window.act(vec![key(Key::ArrowDown)]);
    // The cards that read no time are folded, so Down skips them.
    let down = focused(&window.settle());
    assert!(down.starts_with("Don't read this file"), "{down}");
    window.act(vec![key(Key::ArrowUp)]);
    window.act(vec![key(Key::ArrowUp)]);
    let up = focused(&window.settle());
    assert!(up.starts_with(GENERIC) && !up.starts_with(UTC), "{up}");
    window.act(vec![key(Key::ArrowDown)]);
    window.act(vec![key(Key::Space)]);
    assert_eq!(sampled(&mut window), UTC);
    // Tab goes on to the sample and the buttons, in order.
    let mut passed = Vec::new();
    for _ in 0..40 {
        window.act(vec![key(Key::Tab)]);
        let now = focused(&window.settle());
        if now.starts_with("Apply how web.log is read") {
            break;
        }
        passed.push(now);
    }
    let order: Vec<&str> = [
        "Sample from the start",
        "Sample from the marked line",
        "Open the full preview",
        "Your file, as this profile reads it",
    ]
    .into_iter()
    .filter(|name| passed.iter().any(|one| one.starts_with(name)))
    .collect();
    assert_eq!(order.len(), 3, "{passed:?}");
    window.act(vec![key(Key::Escape)]);
    let text = window.text();
    assert!(!text.contains(&drawer_heading("web.log")), "{text}");
    assert_eq!(profile_of(&window, source), None, "nothing was applied");
}

#[test]
fn the_full_preview_opens_from_the_drawer_and_back_returns_to_it() {
    let (mut window, _) = drawer(20, "Z");
    click_card(&mut window, UTC);
    sampled(&mut window);
    click(&mut window, "Open full preview");
    says(&mut window, "Preview of web.log");
    click(&mut window, "Back");
    says(&mut window, &drawer_heading("web.log"));
    // The sample stays.
    assert_eq!(sampled(&mut window), UTC);
}

#[test]
fn a_chart_with_a_source_that_lacks_a_zone_leads_to_its_drawer() {
    let mut window = Window::new();
    window.size = vec2(1200.0, 1800.0);
    let source = open(&mut window, "web.log", &web_log(20, ""));
    let mut lacking = ReadingChoice::default();
    lacking.set_builtin(Some(BuiltinProfile::GenericText));
    // A saved workspace can bring back such a choice.
    choose(&mut window, source, lacking);
    window.send(vec![key_with(Key::E, Modifiers::CTRL)]);
    let started = std::time::Instant::now();
    while window
        .main
        .workbench()
        .frequency()
        .is_none_or(|events| events.stage() != &FrequencyStage::Counted)
    {
        window.settle();
        assert!(started.elapsed().as_secs() < 10);
    }
    says(&mut window, &format!("web.log: {NO_ZONE}."));
    click(&mut window, "Choose a time zone…");
    crate::live::wait_for(&mut window, &drawer_heading("web.log"));
    says(&mut window, "Time zone of this file");
}

#[test]
fn in_the_smallest_window_the_drawer_takes_the_width_and_tab_brings_each_control_into_view() {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    open(&mut window, "web.log", &web_log(200, ""));
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    window.settle();
    open_drawer_from_table(&mut window, "web.log");
    crate::live::wait_for(&mut window, " · Suggested");
    let mut chosen = false;
    let mut reached = Vec::new();
    for _ in 0..80 {
        let output = window.settle();
        let now = focused(&output);
        if now.starts_with(GENERIC) && !now.starts_with(UTC) && !chosen {
            window.act(vec![key(Key::Space)]);
            chosen = true;
            continue;
        }
        let tree = Tree::of(&output);
        if let Some(bounds) = tree.focus_bounds() {
            let screen = Rect::from_min_size(Pos2::ZERO, window.size);
            assert!(screen.contains(bounds.center()), "{now} at {bounds:?}");
            assert!(focus_is_seen(&window, &output), "{now} is not seen");
        }
        if now.starts_with("Cancel") || now == "Cancel" {
            break;
        }
        reached.push(now);
        window.send(vec![key(Key::Tab)]);
    }
    assert!(chosen, "{reached:?}");
    for name in [
        "Time zone of web.log",
        "UTC: the times of web.log are already UTC",
    ] {
        assert!(
            reached.iter().any(|one| one == name),
            "{name} in {reached:?}"
        );
    }
    // The drawer is over all of the width.
    let drawn = crate::support::texts(&window.settle());
    let heading = drawn
        .iter()
        .find(|(_, text)| *text == drawer_heading("web.log"));
    assert!(
        heading.is_some_and(|(rect, _)| rect.min.x < 120.0),
        "{heading:?}"
    );
}

#[test]
fn apply_with_no_card_chosen_does_not_make_the_file_text_only() {
    let (mut window, source) = drawer(20, "Z");
    // Only "Don't read this file" chooses text only; at first no card is
    // chosen.
    let tree = Tree::of(&window.settle());
    let chosen = tree
        .all(eframe::egui::accesskit::Role::Button)
        .into_iter()
        .filter(|node| node.is_selected() == Some(true))
        .map(crate::accessible::name)
        .collect::<Vec<_>>();
    assert!(chosen.is_empty(), "{chosen:?}");
    click(&mut window, "Apply");
    assert_eq!(profile_of(&window, source), None);
    let label = window.main.workbench().reading_label(source);
    assert_eq!(label, Some(logsy_app::ReadingLabel::SetUp));
    // A chosen card is said to be chosen.
    open_drawer(&mut window, "web.log");
    click_card(&mut window, UTC);
    let tree = Tree::of(&window.settle());
    let chosen = tree
        .all(eframe::egui::accesskit::Role::Button)
        .into_iter()
        .filter(|node| node.is_selected() == Some(true))
        .map(crate::accessible::name)
        .collect::<Vec<_>>();
    assert_eq!(chosen.len(), 1, "{chosen:?}");
    assert!(chosen[0].starts_with(UTC), "{chosen:?}");
}

/// Apply, the one action that finishes the drawer, is the primary button:
/// filled with the accent (UI polish P3). Cancel and Close are not.
#[test]
fn apply_is_the_one_primary_button_of_the_drawer() {
    use eframe::egui::Shape;
    let (mut window, _) = drawer(20, "Z");
    let output = window.settle();
    let fill_behind = |label: &str| {
        let text = crate::support::texts(&output)
            .into_iter()
            .find(|(_, text)| text == label)
            .unwrap_or_else(|| panic!("no {label}"))
            .0;
        output
            .shapes
            .iter()
            .rev()
            .find_map(|clipped| match &clipped.shape {
                Shape::Rect(shape) if shape.rect.contains_rect(text) && shape.fill.a() > 0 => {
                    Some(shape.fill)
                }
                _ => None,
            })
    };
    let accent = logsy_app::ui::NEUTRAL_VIOLET.accent;
    assert_eq!(fill_behind("Apply"), Some(accent));
    assert_ne!(fill_behind("Cancel"), Some(accent));
    assert_ne!(fill_behind("Close"), Some(accent));
}
