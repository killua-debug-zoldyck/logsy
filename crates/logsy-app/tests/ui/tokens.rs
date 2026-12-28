//! The palette keeps the contrast that DESIGN.md states.

use eframe::egui::Color32;
use logsy_app::ui::{NEUTRAL_VIOLET, Palette};

use crate::colour_math::contrast;

fn rounded(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn surfaces(palette: &Palette) -> [Color32; 4] {
    [
        palette.background,
        palette.sidebar,
        palette.surface,
        palette.hover,
    ]
}

/// WCAG AA for normal text.
const AA: f64 = 4.5;

#[test]
fn the_colours_are_the_ones_of_the_design_document() {
    // DESIGN.md arrives with CRLF in some checkouts; whole lines do not matter.
    let design = include_str!("../../../../DESIGN.md");
    for (token, color) in [
        ("Background", NEUTRAL_VIOLET.background),
        ("Sidebar", NEUTRAL_VIOLET.sidebar),
        ("Surface", NEUTRAL_VIOLET.surface),
        ("Hover", NEUTRAL_VIOLET.hover),
        ("Border", NEUTRAL_VIOLET.border),
        ("Primary accent", NEUTRAL_VIOLET.accent),
        ("Selection", NEUTRAL_VIOLET.selection),
        ("Primary text", NEUTRAL_VIOLET.primary_text),
        ("Secondary text", NEUTRAL_VIOLET.secondary_text),
        ("Muted text", NEUTRAL_VIOLET.muted_text),
        ("Information", NEUTRAL_VIOLET.information),
        ("Warning", NEUTRAL_VIOLET.warning),
        ("Error", NEUTRAL_VIOLET.error),
        ("Search match (behind text)", NEUTRAL_VIOLET.search_match),
    ] {
        let hex = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
        let row = format!("| {token} | `{hex}` |");
        assert!(design.contains(&row), "DESIGN.md has no {row}");
    }
}

#[test]
fn every_text_colour_passes_aa_on_every_surface() {
    for surface in surfaces(&NEUTRAL_VIOLET) {
        for text in [
            NEUTRAL_VIOLET.primary_text,
            NEUTRAL_VIOLET.secondary_text,
            NEUTRAL_VIOLET.muted_text,
            NEUTRAL_VIOLET.accent,
            NEUTRAL_VIOLET.information,
            NEUTRAL_VIOLET.warning,
            NEUTRAL_VIOLET.error,
        ] {
            let ratio = contrast(text, surface);
            assert!(ratio >= AA, "{text:?} on {surface:?} is {ratio:.2}:1");
        }
    }
}

#[test]
fn muted_text_has_the_stated_ratios() {
    assert_eq!(
        rounded(contrast(NEUTRAL_VIOLET.muted_text, NEUTRAL_VIOLET.hover)),
        4.59
    );
    let others = [
        NEUTRAL_VIOLET.background,
        NEUTRAL_VIOLET.sidebar,
        NEUTRAL_VIOLET.surface,
    ]
    .map(|surface| rounded(contrast(NEUTRAL_VIOLET.muted_text, surface)));
    assert_eq!(others.iter().copied().fold(f64::INFINITY, f64::min), 5.16);
    assert_eq!(others.iter().copied().fold(0.0, f64::max), 6.20);
}

#[test]
fn the_border_has_the_stated_ratios_and_is_decoration_only() {
    let ratios =
        surfaces(&NEUTRAL_VIOLET).map(|surface| rounded(contrast(NEUTRAL_VIOLET.border, surface)));
    assert_eq!(ratios.iter().copied().fold(f64::INFINITY, f64::min), 1.45);
    assert_eq!(ratios.iter().copied().fold(0.0, f64::max), 1.96);
}

#[test]
fn selected_text_passes_aa() {
    for text in [
        NEUTRAL_VIOLET.primary_text,
        NEUTRAL_VIOLET.secondary_text,
        NEUTRAL_VIOLET.information,
        NEUTRAL_VIOLET.warning,
        NEUTRAL_VIOLET.error,
    ] {
        let ratio = contrast(text, NEUTRAL_VIOLET.selection);
        assert!(ratio >= AA, "{text:?} is {ratio:.2}:1");
    }
}

#[test]
fn severity_colours_have_the_stated_ratios() {
    let design = include_str!("../../../../DESIGN.md");
    for (token, color) in [
        ("Information", NEUTRAL_VIOLET.information),
        ("Warning", NEUTRAL_VIOLET.warning),
        ("Error", NEUTRAL_VIOLET.error),
    ] {
        let on = |behind| contrast(color, behind);
        let ratios = format!(
            "| {:.2}:1 | {:.2}:1 |",
            on(NEUTRAL_VIOLET.background),
            on(NEUTRAL_VIOLET.selection)
        );
        let row = design
            .lines()
            .find(|line| line.starts_with(&format!("| {token} |")));
        let row = row.unwrap_or_default();
        assert!(row.contains(&ratios), "{ratios} is not in {row:?}");
    }
    // Why debug and trace are drawn in secondary text on a selection.
    let muted = contrast(NEUTRAL_VIOLET.muted_text, NEUTRAL_VIOLET.selection);
    assert!(muted < AA);
    assert!(design.contains(&format!("{muted:.2}:1")), "{muted:.2}");
}

#[test]
fn only_primary_text_is_readable_on_a_search_match() {
    let design = include_str!("../../../../DESIGN.md");
    let on_match = |color| contrast(color, NEUTRAL_VIOLET.search_match);
    assert!(on_match(NEUTRAL_VIOLET.primary_text) >= AA);
    for color in [
        NEUTRAL_VIOLET.primary_text,
        NEUTRAL_VIOLET.warning,
        NEUTRAL_VIOLET.error,
    ] {
        let ratio = format!("{:.2}:1", on_match(color));
        assert!(design.contains(&ratio), "{ratio}");
    }
    let behind = contrast(NEUTRAL_VIOLET.search_match, NEUTRAL_VIOLET.background);
    let row = format!("| Search match (behind text) | `#665200` | {behind:.2}:1 |");
    assert!(design.contains(&row), "{row}");
}
