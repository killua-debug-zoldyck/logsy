//! The chart-series colours keep what DESIGN.md states: contrast against
//! the surfaces they are drawn on, and distance from each other and from
//! the colours they must not be taken for, also with colour blindness.

use eframe::egui::Color32;
use logsy_app::ui::NEUTRAL_VIOLET;

use crate::colour_math::{VISIONS, Vision, contrast, distance};

/// The six, with the name DESIGN.md gives them.
fn series() -> [(&'static str, Color32); 6] {
    let names = [
        "1 aqua",
        "2 magenta",
        "3 yellow",
        "4 blue",
        "5 ochre",
        "6 violet",
    ];
    let mut named = [("", Color32::BLACK); 6];
    for ((slot, name), color) in named.iter_mut().zip(names).zip(NEUTRAL_VIOLET.series) {
        *slot = (name, color);
    }
    named
}

/// Least distances: as seen normally, and with colour blindness.
const NORMAL: f64 = 15.0;
const SIMULATED: f64 = 10.0;

fn least(vision: Vision) -> f64 {
    if vision == Vision::Normal {
        NORMAL
    } else {
        SIMULATED
    }
}

#[test]
fn the_distance_measure_is_right_on_black_and_white() {
    let apart = distance(Color32::BLACK, Color32::WHITE, Vision::Normal);
    assert!((apart - 100.0).abs() < 0.01, "{apart}");
    for vision in VISIONS {
        assert!(distance(Color32::BLACK, Color32::BLACK, vision) < 1e-9);
    }
    // This red and green are far apart, but nearly one for a deutan.
    let red = Color32::from_rgb(0xC8, 0, 0);
    let green = Color32::from_rgb(0, 0x8C, 0);
    assert!(distance(red, green, Vision::Normal) > 30.0);
    assert!(distance(red, green, Vision::Deutan) < 2.0);
}

#[test]
fn the_series_colours_are_the_ones_of_the_design_document() {
    let design = include_str!("../../../../DESIGN.md");
    for (name, color) in series() {
        let hex = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
        let row = format!("| {name} | `{hex}` |");
        assert!(design.contains(&row), "DESIGN.md has no {row}");
    }
}

#[test]
fn every_series_is_seen_against_background_and_surface() {
    let design = include_str!("../../../../DESIGN.md");
    for (name, color) in series() {
        let on = |behind| contrast(color, behind);
        let (background, surface) = (on(NEUTRAL_VIOLET.background), on(NEUTRAL_VIOLET.surface));
        // WCAG 2 for graphical objects.
        assert!(background >= 3.0 && surface >= 3.0, "{name}");
        let ratios = format!("| {background:.2}:1 | {surface:.2}:1 |");
        let row = design
            .lines()
            .find(|line| line.starts_with(&format!("| {name} |")));
        assert!(
            row.unwrap_or_default().contains(&ratios),
            "{name}: {ratios}"
        );
    }
}

#[test]
fn series_are_far_from_each_other_and_from_reserved_colours() {
    let reserved = [
        NEUTRAL_VIOLET.information,
        NEUTRAL_VIOLET.warning,
        NEUTRAL_VIOLET.error,
        NEUTRAL_VIOLET.accent,
        NEUTRAL_VIOLET.search_match,
    ];
    for vision in VISIONS {
        for (name, color) in series() {
            for other in reserved {
                let apart = distance(color, other, vision);
                assert!(
                    apart >= least(vision),
                    "{name} and {other:?}, {vision:?}: {apart:.1}"
                );
            }
            for (other_name, other) in series() {
                if other_name != name {
                    let apart = distance(color, other, vision);
                    assert!(
                        apart >= least(vision),
                        "{name} and {other_name}, {vision:?}: {apart:.1}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_series_close_to_the_text_of_debug_and_no_level_are_said() {
    // Bars of debug and trace are drawn in muted text, those of no level
    // in secondary text.
    let texts = [
        ("secondary", NEUTRAL_VIOLET.secondary_text),
        ("muted", NEUTRAL_VIOLET.muted_text),
    ];
    let mut close = Vec::new();
    for vision in VISIONS {
        for (name, color) in series() {
            for (text, other) in texts {
                let apart = distance(color, other, vision);
                if apart < least(vision) {
                    close.push(format!("{name}/{text}/{vision:?}/{apart:.1}"));
                }
            }
        }
    }
    assert_eq!(
        close,
        ["5 ochre/muted/Normal/13.7", "2 magenta/muted/Deutan/5.5"]
    );
    let design = include_str!("../../../../DESIGN.md");
    assert!(design.contains("5 ochre is 13.7 from Muted text as seen normally"));
    assert!(design.contains("with deuteranopia, 2 magenta is 5.5 from Muted text"));
}
