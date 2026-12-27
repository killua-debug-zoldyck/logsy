//! Colours that mean something, as seen with and without colour blindness
//!: the focus mark on everything it is drawn on, and the groups of
//! the Events chart's stack. DESIGN.md states the values these tests keep.

use eframe::egui::Color32;
use logsy_app::ui::NEUTRAL_VIOLET;

use crate::colour_math::{VISIONS, contrast, distance};

/// WCAG 2.1 for graphical objects and the parts of controls.
const NON_TEXT: f64 = 3.0;

/// What the focus line is drawn on: every surface, a control that is
/// switched on (the selection), a search match and every highlight tint.
fn behind_focus() -> [(&'static str, Color32); 10] {
    let tints = NEUTRAL_VIOLET.highlight;
    [
        ("background", NEUTRAL_VIOLET.background),
        ("sidebar", NEUTRAL_VIOLET.sidebar),
        ("surface", NEUTRAL_VIOLET.surface),
        ("hover", NEUTRAL_VIOLET.hover),
        ("selection", NEUTRAL_VIOLET.selection),
        ("search match", NEUTRAL_VIOLET.search_match),
        ("critical tint", tints.critical),
        ("important tint", tints.important),
        ("notice tint", tints.notice),
        ("positive tint", tints.positive),
    ]
}

#[test]
fn the_focus_line_is_seen_on_everything_it_is_drawn_on() {
    let design = include_str!("../../../../DESIGN.md");
    let lowest = behind_focus()
        .iter()
        .map(|(name, behind)| {
            let ratio = contrast(NEUTRAL_VIOLET.accent, *behind);
            assert!(
                ratio >= NON_TEXT,
                "the focus line on {name} is {ratio:.2}:1"
            );
            ratio
        })
        .fold(f64::INFINITY, f64::min);
    let stated = format!("at least {lowest:.2}:1 against everything it is drawn on");
    assert!(design.contains(&stated), "DESIGN.md does not say: {stated}");
}

/// The groups of the Events chart's stack, from the bottom, as
/// `frequency_marks` draws them; critical shares the error colour and is
/// hatched.
fn stack() -> [(&'static str, Color32); 5] {
    [
        ("Error", NEUTRAL_VIOLET.error),
        ("Warning", NEUTRAL_VIOLET.warning),
        ("Information", NEUTRAL_VIOLET.information),
        ("Debug and trace", NEUTRAL_VIOLET.muted_text),
        ("No level", NEUTRAL_VIOLET.secondary_text),
    ]
}

/// Least distance (OKLab x 100) of neighbours in the stack, in any vision.
const NEIGHBOURS_APART: f64 = 8.0;

#[test]
fn neighbours_in_the_stack_are_apart_but_the_two_greys() {
    let design = include_str!("../../../../DESIGN.md");
    let stack = stack();
    for vision in VISIONS {
        for pair in stack.windows(2) {
            let [(below, low), (above, high)] = pair else {
                continue;
            };
            let apart = distance(*low, *high, vision);
            if *below == "Debug and trace" {
                // Both are greys of text: the same in every vision.
                let stated = format!("{apart:.1} apart in every vision");
                assert!(design.contains(&stated), "DESIGN.md does not say: {stated}");
            } else {
                assert!(
                    apart >= NEIGHBOURS_APART,
                    "{below} and {above} are {apart:.1} apart with {vision:?}"
                );
            }
        }
    }
}
