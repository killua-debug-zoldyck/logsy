//! The top occurrences of a field on screen: asked for in the
//! Events tab's form, drawn as ranked bars in the shared chart view, with
//! exact totals and each value in words.

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, ViewportId, vec2};
use logsy_app::ui::sizes;
use logsy_parser::BuiltinProfile;

use crate::accessible::{Tree, name};
use crate::frequency::{counted, focus_plot};
use crate::log_window::{Window, key, key_with};
use crate::support::all_text;
use crate::timeline_room::{seen, walk_to};
use crate::timeline_support::{choice, choose, click, open, says, text_log};

/// `c.log` of eight JSON events whose messages are b a c c a c c b and one
/// without a message, and
/// `a.log` of generic text, whose profile has no `message` field; the
/// Events chart shown and expanded.
fn window() -> Window {
    let mut window = Window::with_config(crate::timeline_support::quick());
    let a = open(&mut window, "a.log", &text_log(4));
    let messages = ["b", "a", "c", "c", "a", "c", "c", "b"];
    let text: String = messages
        .iter()
        .enumerate()
        .map(|(index, message)| {
            format!(
                "{{\"timestamp\":\"2026-03-01T09:00:{index:02}.000Z\",\"level\":\"INFO\",\
                 \"message\":\"{message}\"}}\n"
            )
        })
        .chain(std::iter::once(
            "{\"timestamp\":\"2026-03-01T09:00:09.000Z\",\"level\":\"INFO\"}\n".to_owned(),
        ))
        .collect();
    let c = open(&mut window, "c.log", text.as_bytes());
    choose(&mut window, a, choice(BuiltinProfile::GenericText));
    choose(&mut window, c, choice(BuiltinProfile::JsonLines));
    window.ctx.enable_accesskit();
    // The size Logsy opens with, for room under the bars.
    window.size = vec2(sizes::WINDOW[0], sizes::WINDOW[1]);
    window.send(vec![key_with(Key::E, Modifiers::CTRL)]);
    counted(&mut window);
    crate::frequency::expand(&mut window);
    window
}

/// Types `field` as the field of the top values, presses Enter and shows
/// them.
fn top_values_of(window: &mut Window, field: &str) {
    click(window, "Top values of field");
    window.send(vec![Event::Text(field.to_owned())]);
    window.send(vec![key(Key::Enter)]);
    counted(window);
    click(window, "Top values");
}

#[test]
fn without_a_field_the_top_values_say_how_to_ask_for_them() {
    let mut window = window();
    click(&mut window, "Top values");
    says(
        &mut window,
        "Type a field of the profiles in Top values of field above, then press Enter.",
    );
}

#[test]
fn the_values_are_ranked_with_exact_totals_and_said_in_words() {
    let mut window = window();
    top_values_of(&mut window, "message");
    says(
        &mut window,
        "message: 8 events with a value, 3 different; 1 without the field, 0 not valid.",
    );
    says(
        &mut window,
        "Shown: the 3 most frequent. Not shown: 0 events with other values, 0 past the limit \
         of 10,000 different values, 0 longer than 1,024 bytes.",
    );
    says(&mut window, "a.log has no field message.");
    says(
        &mut window,
        "Top values count every event of the counted files, whatever its time.",
    );
    let tree = Tree::of(&window.settle());
    assert_eq!(name(tree.one(Role::Figure)), "Top values of message");
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    says(
        &mut window,
        "Rank 1 of 3: c: 4 events, first in c.log, line 3",
    );
    window.send(vec![key_with(Key::ArrowRight, Modifiers::SHIFT)]);
    let chosen = "Ranks 1 to 2 of 3: 6 events; c: 4, b: 2";
    says(&mut window, chosen);
    let tree = Tree::of(&window.settle());
    assert_eq!(tree.one(Role::Figure).value(), Some(chosen));
    // The ranks, not the times, are along the bottom.
    assert!(!window.text().contains("UTC\n2026"), "{}", window.text());
}

#[test]
fn a_small_window_keeps_the_bars_and_an_idle_one_asks_for_no_frame() {
    let mut window = window();
    top_values_of(&mut window, "message");
    window.size = vec2(640.0, 480.0);
    let output = window.settle();
    let tree = Tree::of(&output);
    let Some(plot) = tree.one(Role::Figure).bounds() else {
        panic!("no plot: {}", all_text(&output));
    };
    assert!(plot.y1 - plot.y0 >= 40.0, "{plot:?}");
    assert!(plot.y1 <= 480.0 && plot.x1 <= 640.0, "{plot:?}");
    let text = seen(&window, &output);
    assert!(text.iter().any(|one| one == "Rank"), "{text:?}");
    let output = window.send(Vec::new());
    let viewport = &output.viewport_output[&ViewportId::ROOT];
    assert!(viewport.repaint_delay > std::time::Duration::from_secs(3_600));
    // In the smallest window the chart is only its header, whose options
    // scroll; the keyboard brings them into view.
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    walk_to(&mut window, key(Key::Tab), "Top values", |one| {
        one == "Top values"
    });
}
