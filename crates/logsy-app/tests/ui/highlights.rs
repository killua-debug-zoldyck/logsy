//! How the user's highlight rules are drawn in the log (ADR 0020):
//! a tint and an underline of its own for each style, italic for muted.

use eframe::egui::accesskit::Role;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Color32, FullOutput, Key, Modifiers, Rect, Shape};
use logsy_app::ui::{NEUTRAL_VIOLET, sizes};
use logsy_search::{CaseSensitivity, LiteralPattern, RegexLimits};
use logsy_workspace::{HighlightRule, HighlightRules, HighlightStyle, PatternSpec};

use crate::accessible::{name, spoken, tree};
use crate::log_window::{Window, key_with};
use crate::search::{is_in_log, search};
use crate::support::must;

const LOG: &[u8] = b"12:00 [INFO] start\n12:00 [ERROR] db timeout here\n12:00 [INFO] end\n";

fn rule(text: &str, style: HighlightStyle) -> HighlightRule {
    HighlightRule {
        pattern: PatternSpec::Literal(LiteralPattern {
            text: text.to_owned(),
            case: CaseSensitivity::Sensitive,
            whole_word: false,
        }),
        style,
    }
}

/// A window on `LOG` that highlights `text` in `style`.
fn highlighting(text: &str, style: HighlightStyle) -> Window {
    let mut window = Window::showing(LOG);
    let rules = must(HighlightRules::new(
        "Test",
        vec![rule(text, style)],
        &RegexLimits::default(),
    ));
    must(window.main.workbench_mut().set_highlight_rules(Some(rules)));
    window.settle();
    window
}

/// How `word` is drawn in the second line of the log, not in a list.
fn format_of(output: &FullOutput, word: &str) -> TextFormat {
    let drawn: Vec<&LayoutJob> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text)
                if text.galley.text() == "12:00 [ERROR] db timeout here"
                    && is_in_log(output, Rect::from_min_size(text.pos, text.galley.size())) =>
            {
                Some(&*text.galley.job)
            }
            _ => None,
        })
        .collect();
    assert_eq!(drawn.len(), 1, "{word}");
    let job = drawn[0];
    let section = job.sections.iter().find(|section| {
        let range = section.byte_range.start.0..section.byte_range.end.0;
        job.text.get(range) == Some(word)
    });
    match section {
        Some(section) => section.format.clone(),
        None => panic!("{word} is not drawn on its own in {:?}", job.sections),
    }
}

fn flat(shape: &Shape, into: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|one| flat(one, into)),
        other => into.push(other.clone()),
    }
}

/// The thin lines and dots in primary text: the underline of a highlight,
/// as the height of each above the lowest and its length (0 for a dot), in
/// order.
fn cue(output: &FullOutput) -> Vec<(i32, i32)> {
    let mut shapes = Vec::new();
    for clipped in &output.shapes {
        flat(&clipped.shape, &mut shapes);
    }
    let lines: Vec<_> = shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::LineSegment { points, stroke }
                if stroke.color == NEUTRAL_VIOLET.primary_text
                    && stroke.width == sizes::THIN_LINE
                    && points[0].y == points[1].y =>
            {
                Some((points[0].y, (points[1].x - points[0].x).abs()))
            }
            Shape::Circle(dot) if dot.fill == NEUTRAL_VIOLET.primary_text => {
                Some((dot.center.y, 0.0))
            }
            _ => None,
        })
        .collect();
    let lowest = lines.iter().map(|(y, _)| *y).fold(f32::MIN, f32::max);
    let mut cue: Vec<_> = lines
        .iter()
        .map(|(y, length)| ((lowest - y).round() as i32, length.round() as i32))
        .collect();
    cue.sort_unstable();
    cue.dedup_by_key(|(height, length)| (*height, *length));
    cue
}

fn tint_of(style: HighlightStyle) -> Option<Color32> {
    let tints = NEUTRAL_VIOLET.highlight;
    match style {
        HighlightStyle::Critical => Some(tints.critical),
        HighlightStyle::Important => Some(tints.important),
        HighlightStyle::Notice => Some(tints.notice),
        HighlightStyle::Positive => Some(tints.positive),
        HighlightStyle::Muted => None,
    }
}

#[test]
fn a_tinted_highlight_has_its_tint_behind_primary_text() {
    for style in HighlightStyle::ALL {
        let Some(tint) = tint_of(style) else {
            continue;
        };
        let mut window = highlighting("timeout", style);
        let format = format_of(&window.settle(), "timeout");
        assert_eq!(format.background, tint, "{style:?}");
        assert_eq!(format.color, NEUTRAL_VIOLET.primary_text, "{style:?}");
        assert!(!format.italics, "{style:?}");
    }
}

#[test]
fn a_level_word_in_a_tinted_highlight_is_primary_text() {
    let mut window = highlighting("ERROR", HighlightStyle::Critical);
    let format = format_of(&window.settle(), "ERROR");
    assert_eq!(format.background, NEUTRAL_VIOLET.highlight.critical);
    assert_eq!(format.color, NEUTRAL_VIOLET.primary_text);
}

#[test]
fn a_muted_highlight_is_italic_secondary_text_without_a_tint() {
    let mut window = highlighting("timeout", HighlightStyle::Muted);
    let format = format_of(&window.settle(), "timeout");
    assert!(format.italics);
    assert_eq!(format.color, NEUTRAL_VIOLET.secondary_text);
    assert_eq!(format.background, Color32::TRANSPARENT);
    // A muted level word keeps the colour of its severity.
    let mut window = highlighting("ERROR", HighlightStyle::Muted);
    let format = format_of(&window.settle(), "ERROR");
    assert!(format.italics);
    assert_eq!(format.color, NEUTRAL_VIOLET.error);
}

#[test]
fn each_style_has_an_underline_of_its_own() {
    let mut seen = Vec::new();
    for style in HighlightStyle::ALL {
        let mut window = highlighting("timeout", style);
        let cue = cue(&window.settle());
        let expected_lines = match style {
            HighlightStyle::Muted => 0,
            _ => 1,
        };
        assert!(cue.len() >= expected_lines, "{style:?}: {cue:?}");
        assert!(
            !seen.contains(&cue),
            "{style:?} looks like another: {cue:?}"
        );
        seen.push(cue);
    }
}

#[test]
fn an_underline_stays_on_a_search_match_and_the_match_colour_wins() {
    let mut window = highlighting("timeout", HighlightStyle::Critical);
    let alone = cue(&window.settle());
    search(&mut window, "timeout");
    let output = window.settle();
    assert_eq!(
        format_of(&output, "timeout").background,
        NEUTRAL_VIOLET.search_match
    );
    assert_eq!(cue(&output), alone);
}

#[test]
fn an_underline_is_drawn_over_a_selection() {
    let mut window = highlighting("timeout", HighlightStyle::Notice);
    let alone = cue(&window.settle());
    window.act(vec![key_with(Key::ArrowDown, Modifiers::CTRL)]);
    window.act(vec![key_with(Key::End, Modifiers::SHIFT)]);
    let output = window.settle();
    assert_eq!(cue(&output), alone);
    let mut shapes = Vec::new();
    for clipped in &output.shapes {
        flat(&clipped.shape, &mut shapes);
    }
    let selection = shapes.iter().position(
        |shape| matches!(shape, Shape::Rect(rect) if rect.fill == NEUTRAL_VIOLET.selection),
    );
    let underline = shapes.iter().rposition(|shape| match shape {
        Shape::LineSegment { stroke, .. } => stroke.color == NEUTRAL_VIOLET.primary_text,
        Shape::Circle(dot) => dot.fill == NEUTRAL_VIOLET.primary_text,
        _ => false,
    });
    let (Some(selection), Some(underline)) = (selection, underline) else {
        panic!("no selection or no underline");
    };
    assert!(selection < underline, "the selection hides the underline");
}

#[test]
fn a_screen_reader_hears_which_styles_a_line_has() {
    let mut window = spoken(highlighting("timeout", HighlightStyle::Critical));
    let tree = tree(&mut window);
    let items: Vec<String> = tree
        .all(Role::ListBoxOption)
        .into_iter()
        .map(name)
        .collect();
    assert_eq!(
        items[1],
        "Line 2, highlighted Critical: 12:00 [ERROR] db timeout here"
    );
    assert_eq!(items[0], "Line 1: 12:00 [INFO] start");
}
