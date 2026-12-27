//! The colours of the highlight styles (ADR 0020) keep what DESIGN.md
//! states: text stays readable on them, they stay apart from each other and
//! from the colours behind text that mean something else.

use eframe::egui::Color32;
use logsy_app::ui::NEUTRAL_VIOLET;

use crate::colour_math::{VISIONS, Vision, contrast, distance};

/// The four tints, with the name of their style.
fn tints() -> [(&'static str, Color32); 4] {
    let tints = NEUTRAL_VIOLET.highlight;
    [
        ("critical", tints.critical),
        ("important", tints.important),
        ("notice", tints.notice),
        ("positive", tints.positive),
    ]
}

/// The colours behind text that are not highlights, and which a tint must
/// not be taken for.
fn other_backgrounds() -> [(&'static str, Color32); 4] {
    [
        ("background", NEUTRAL_VIOLET.background),
        ("hover", NEUTRAL_VIOLET.hover),
        ("selection", NEUTRAL_VIOLET.selection),
        ("search match", NEUTRAL_VIOLET.search_match),
    ]
}

fn hex(color: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

fn design_row(name: &str) -> &'static str {
    let design = include_str!("../../../../DESIGN.md");
    let start = format!("| {name} |");
    design
        .lines()
        .find(|line| line.starts_with(&start))
        .unwrap_or_default()
}

/// WCAG AA for normal text.
const AA: f64 = 4.5;
/// Least distances between the colours behind text, as seen normally and with
/// colour blindness. Lower than those of chart series (15 and 10): a dark tint
/// under readable text has little lightness to spare, and colour blindness
/// keeps mostly lightness. The underline of each style tells them apart.
const NORMAL: f64 = 10.0;
const SIMULATED: f64 = 4.0;

#[test]
fn each_tint_is_in_the_design_document_with_its_ratios() {
    for (name, color) in tints() {
        let on_tint = contrast(NEUTRAL_VIOLET.primary_text, color);
        let behind = contrast(color, NEUTRAL_VIOLET.background);
        let cells = format!("| `{}` | {on_tint:.2}:1 | {behind:.2}:1 |", hex(color));
        let row = design_row(name);
        assert!(row.contains(&cells), "{name}: {cells} is not in {row:?}");
    }
}

#[test]
fn primary_text_passes_aa_on_every_tint() {
    for (name, color) in tints() {
        let ratio = contrast(NEUTRAL_VIOLET.primary_text, color);
        assert!(ratio >= AA, "{name}: {ratio:.2}");
    }
}

#[test]
fn level_colours_fail_on_some_tints_so_text_on_them_is_primary() {
    // Why DESIGN.md asks for primary text on a tint, as on a search match.
    let critical = NEUTRAL_VIOLET.highlight.critical;
    let error = contrast(NEUTRAL_VIOLET.error, critical);
    let warning = contrast(NEUTRAL_VIOLET.warning, critical);
    assert!(error < AA && warning < AA, "{error:.2} {warning:.2}");
    let design = include_str!("../../../../DESIGN.md");
    for ratio in [warning, error] {
        assert!(design.contains(&format!("{ratio:.2}:1")), "{ratio:.2}");
    }
}

#[test]
fn tints_are_apart_from_each_other_and_from_other_backgrounds() {
    let least = |vision| {
        if vision == Vision::Normal {
            NORMAL
        } else {
            SIMULATED
        }
    };
    for vision in VISIONS {
        for (name, color) in tints() {
            let others = tints().into_iter().filter(|(other, _)| *other != name);
            for (other, other_color) in others.chain(other_backgrounds()) {
                let apart = distance(color, other_color, vision);
                assert!(
                    apart >= least(vision),
                    "{name} and {other}, {vision:?}: {apart:.1}"
                );
            }
        }
    }
}

#[test]
fn muted_text_of_a_rule_is_secondary_text_and_readable_where_lines_are_drawn() {
    // A muted highlight has no tint: its text is drawn in Secondary text, in
    // italic, so that it is not taken for line numbers in Muted text.
    let row = design_row("muted");
    assert!(row.contains("Secondary text"), "{row:?}");
    for behind in [
        NEUTRAL_VIOLET.background,
        NEUTRAL_VIOLET.surface,
        NEUTRAL_VIOLET.hover,
    ] {
        let ratio = contrast(NEUTRAL_VIOLET.secondary_text, behind);
        assert!(ratio >= AA, "{ratio:.2}");
    }
    for vision in VISIONS {
        let apart = distance(
            NEUTRAL_VIOLET.secondary_text,
            NEUTRAL_VIOLET.muted_text,
            vision,
        );
        assert!(apart >= SIMULATED, "{vision:?}: {apart:.1}");
    }
}
