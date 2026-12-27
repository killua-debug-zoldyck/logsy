//! The fill patterns of the Events chart's levels (#77): with colour
//! taken away, as in a contrast theme where every level has the text
//! colour, each level's blocks still differ.

use eframe::egui::{Pos2, Rect, pos2, vec2};
use logsy_app::ui::{FillInk, FillMark, FillPattern, LEVEL_FILLS, sizes};

/// How much of each pixel of a block `width` by `height` the pattern
/// inks, from 0 to 1, by sampling 4 by 4 points in each pixel, as an
/// anti-aliased drawing covers it. Marks are painted in order, so a later
/// mark in the background colour takes ink away.
fn ink(pattern: FillPattern, width: f32, height: f32) -> Vec<f32> {
    const SAMPLES: usize = 4;
    let place = Rect::from_min_size(pos2(10.0, 20.0), vec2(width, height));
    let marks = pattern.marks(place);
    let inked_at = |at: Pos2| {
        let mut inked = false;
        for mark in &marks {
            match mark {
                FillMark::Block(block) => {
                    if block.contains(at) {
                        inked = true;
                    }
                }
                FillMark::Line(ends, line_ink) => {
                    if distance_to(at, *ends) <= sizes::THIN_LINE / 2.0 {
                        inked = *line_ink == FillInk::Colour;
                    }
                }
            }
        }
        inked
    };
    let mut pixels = Vec::new();
    for row in 0..height as usize {
        for column in 0..width as usize {
            let mut hits = 0;
            for y in 0..SAMPLES {
                for x in 0..SAMPLES {
                    let within = vec2(
                        (x as f32 + 0.5) / SAMPLES as f32,
                        (y as f32 + 0.5) / SAMPLES as f32,
                    );
                    let at = place.min + vec2(column as f32, row as f32) + within;
                    hits += usize::from(inked_at(at));
                }
            }
            pixels.push(hits as f32 / (SAMPLES * SAMPLES) as f32);
        }
    }
    pixels
}

fn distance_to(at: Pos2, [from, to]: [Pos2; 2]) -> f32 {
    let along = to - from;
    let share = ((at - from).dot(along) / along.length_sq()).clamp(0.0, 1.0);
    at.distance(from + along * share)
}

/// How far two blocks differ without colour: the mean difference of ink
/// per pixel, from 0 (the same) to 1.
fn apart(a: &[f32], b: &[f32]) -> f32 {
    let differ: f32 = a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum();
    differ / a.len() as f32
}

/// The share of the block inked.
fn covered(mask: &[f32]) -> f32 {
    mask.iter().sum::<f32>() / mask.len() as f32
}

/// Least difference of ink for two patterns to count as apart.
const APART: f32 = 0.15;

/// The levels that DESIGN.md gives a pattern of their own, and Critical,
/// which is hatched within the errors.
fn levels() -> [(&'static str, FillPattern); 5] {
    [
        ("Critical", LEVEL_FILLS.critical),
        ("Error", LEVEL_FILLS.error),
        ("Warning", LEVEL_FILLS.warning),
        ("Information", LEVEL_FILLS.information),
        ("No level", LEVEL_FILLS.no_level),
    ]
}

#[test]
fn every_level_has_a_pattern_apart_from_the_others_without_colour() {
    // A legend sample, a narrow bar and a wide one.
    let sizes = [
        (sizes::CHART_LEGEND_SAMPLE, sizes::INTERFACE_TEXT),
        (8.0, 60.0),
        (40.0, 30.0),
    ];
    for (width, height) in sizes {
        let levels = levels();
        for (index, (name, pattern)) in levels.iter().enumerate() {
            for (other, other_pattern) in &levels[index + 1..] {
                let share = apart(
                    &ink(*pattern, width, height),
                    &ink(*other_pattern, width, height),
                );
                assert!(
                    share >= APART,
                    "{name} and {other} differ in {share:.2} of a {width}x{height} block"
                );
            }
        }
    }
}

#[test]
fn a_pattern_leaves_the_background_between_its_marks() {
    let solid = [LEVEL_FILLS.critical, LEVEL_FILLS.error];
    for (name, pattern) in levels() {
        let share = covered(&ink(pattern, 40.0, 30.0));
        if solid.contains(&pattern) {
            assert!(share > 0.5, "{name} covers only {share:.2}");
        } else {
            assert!(
                (0.1..0.6).contains(&share),
                "{name}'s pattern covers {share:.2}"
            );
        }
    }
}

#[test]
fn design_md_states_each_levels_pattern() {
    let design = include_str!("../../../../DESIGN.md");
    let named = |pattern| match pattern {
        FillPattern::Solid => "solid",
        FillPattern::Crosshatch => "crosshatch",
        FillPattern::Hatch => "diagonal hatch",
        FillPattern::Dots => "dots",
        FillPattern::CutHatch => "solid, cut by diagonal lines of Background",
    };
    let rows = [
        ("Critical", LEVEL_FILLS.critical),
        ("Error", LEVEL_FILLS.error),
        ("Warning", LEVEL_FILLS.warning),
        ("Information", LEVEL_FILLS.information),
        ("Debug and trace", LEVEL_FILLS.debug),
        ("No level", LEVEL_FILLS.no_level),
    ];
    for (level, pattern) in rows {
        let row = format!("| {level} | {} |", named(pattern));
        assert!(design.contains(&row), "DESIGN.md has no row: {row}");
    }
}
