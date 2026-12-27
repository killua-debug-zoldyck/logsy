//! The marks of the Events chart: a bar per bucket, stacked by level in
//! five groups from the bottom, and the query's matches as a line with
//! circles. Each group has its own place in the stack, its fill pattern
//! ([`LEVEL_FILLS`]) and its name in the legend, so that none is told by
//! colour alone; critical events are hatched within the errors.

use eframe::egui::{Color32, Painter, Rect, pos2};
use logsy_parser::Severity;

use crate::ui::chart::{ChartGeometry, LegendEntry, LegendSample, draw_fill};
use crate::ui::{FillPattern, LEVEL_FILLS, Palette, sizes};
use crate::{ActiveFrequency, BucketValues};

/// The groups of the stack, from the bottom: their name, colour and
/// pattern.
fn looks(palette: &Palette) -> [(&'static str, Color32, FillPattern); 6] {
    [
        ("Critical", palette.error, LEVEL_FILLS.critical),
        ("Error", palette.error, LEVEL_FILLS.error),
        ("Warning", palette.warning, LEVEL_FILLS.warning),
        ("Information", palette.information, LEVEL_FILLS.information),
        ("Debug and trace", palette.muted_text, LEVEL_FILLS.debug),
        ("No level", palette.secondary_text, LEVEL_FILLS.no_level),
    ]
}

/// The count of each group, in the same order.
fn counts(values: &BucketValues) -> [u64; 6] {
    let level = |level| values.level(level);
    [
        level(Severity::Critical),
        level(Severity::Error),
        level(Severity::Warning),
        level(Severity::Info),
        level(Severity::Debug).saturating_add(level(Severity::Trace)),
        values.no_level,
    ]
}

/// The largest count in view, of a bar or of the query.
pub(super) fn top(active: &ActiveFrequency) -> u64 {
    active
        .window()
        .range()
        .filter_map(|bucket| active.values(bucket..bucket + 1))
        .map(|values| values.total.max(values.query.unwrap_or(0)))
        .max()
        .unwrap_or(0)
}

pub(super) fn draw_marks(
    painter: &Painter,
    palette: &Palette,
    geometry: &ChartGeometry,
    active: &ActiveFrequency,
) {
    let width = geometry.bucket_width();
    // A gap between bars when there is room for one.
    let gap = if width >= 4.0 { 1.0 } else { 0.0 };
    let mut line = Vec::new();
    for bucket in geometry.first..geometry.first + geometry.len {
        let Some(values) = active.values(bucket..bucket + 1) else {
            continue;
        };
        let left = geometry.x_of(bucket);
        let right = (left + width - gap).max(left + 1.0);
        let mut below = 0u64;
        for ((_, color, pattern), count) in looks(palette).into_iter().zip(counts(&values)) {
            if count == 0 {
                continue;
            }
            let above = below.saturating_add(count);
            let place = Rect::from_min_max(
                pos2(left, geometry.y_of(above)),
                pos2(right, geometry.y_of(below)),
            );
            draw_fill(painter, place, pattern, color, palette.background);
            below = above;
        }
        if let Some(matched) = values.query {
            line.push(pos2(left + width / 2.0, geometry.y_of(matched)));
        }
    }
    let series = palette.series[0];
    painter.line(line.clone(), (sizes::CHART_LINE, series));
    if width >= 3.0 * sizes::CHART_MARKER {
        for at in line {
            painter.circle_filled(at, sizes::CHART_MARKER, series);
        }
    }
}

/// The legend: the groups, and the query if there is one.
pub(super) fn legend(palette: &Palette, has_query: bool) -> Vec<LegendEntry> {
    let mut entries: Vec<_> = looks(palette)
        .into_iter()
        .rev()
        .map(|(name, color, pattern)| LegendEntry {
            sample: LegendSample::Block { color, pattern },
            name: name.to_owned(),
        })
        .collect();
    if has_query {
        entries.push(LegendEntry {
            sample: LegendSample::Series(0),
            name: "Matches of the query".to_owned(),
        });
    }
    entries
}

#[cfg(test)]
mod tests {
    use logsy_platform::{ContrastColours, SystemColour};

    use super::{legend, looks};
    use crate::ui::chart::LegendSample;
    use crate::ui::{NEUTRAL_VIOLET, Palette};

    fn high_contrast_black() -> Palette {
        let colour = |red, green, blue| SystemColour { red, green, blue };
        Palette::for_system(Some(&ContrastColours {
            background: colour(0, 0, 0),
            text: colour(255, 255, 255),
            inactive_text: colour(0x3F, 0xF2, 0x3F),
            selected_background: colour(0x1A, 0xEB, 0xFF),
            selected_text: colour(0, 0, 0),
            hyperlink: colour(0xFF, 0xFF, 0),
        }))
    }

    #[test]
    fn the_legend_draws_each_group_as_its_bars_are_drawn() {
        for palette in [NEUTRAL_VIOLET, high_contrast_black()] {
            let entries = legend(&palette, false);
            let bars = looks(&palette);
            // The legend lists the groups from the top of the stack.
            assert_eq!(entries.len(), bars.len());
            for (entry, (name, color, pattern)) in entries.iter().zip(bars.iter().rev()) {
                assert_eq!(entry.name, *name, "the level word stays");
                let LegendSample::Block {
                    color: sample_color,
                    pattern: sample_pattern,
                } = entry.sample
                else {
                    panic!("{name} has no block in the legend");
                };
                assert_eq!((sample_color, sample_pattern), (*color, *pattern), "{name}");
            }
        }
    }

    #[test]
    fn in_a_contrast_theme_the_levels_differ_by_pattern_alone() {
        let palette = high_contrast_black();
        let same_colour: Vec<_> = looks(&palette)
            .into_iter()
            .filter(|(_, color, _)| *color == palette.primary_text)
            .collect();
        let names: Vec<_> = same_colour.iter().map(|(name, ..)| *name).collect();
        assert_eq!(
            names,
            ["Critical", "Error", "Warning", "Information", "No level"]
        );
        for (index, (name, _, pattern)) in same_colour.iter().enumerate() {
            for (other, _, other_pattern) in &same_colour[index + 1..] {
                assert_ne!(pattern, other_pattern, "{name} and {other}");
            }
        }
    }
}
