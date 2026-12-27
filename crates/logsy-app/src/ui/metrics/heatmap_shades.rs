//! The shades of a heatmap's cells: up to [`LEVELS`] steps from the
//! background to the series' colour, each standing for a range of counts
//! that the legend names, so that no count is told by its shade alone.

use eframe::egui::Color32;

use crate::ui::FillPattern;
use crate::ui::chart::{LegendEntry, LegendSample};

/// Steps of shade: few enough to tell apart, also with colour blindness.
const LEVELS: u64 = 4;

/// The counts that each shade stands for, from the lightest: the largest
/// count in view `top` divided into up to [`LEVELS`] ranges, each from one
/// above the last; none for 0.
pub(super) fn shade_ranges(top: u64) -> Vec<(u64, u64)> {
    let mut ranges = Vec::new();
    let mut low = 1;
    for level in 1..=LEVELS {
        let high = (u128::from(top) * u128::from(level)).div_ceil(u128::from(LEVELS));
        let high = u64::try_from(high).unwrap_or(u64::MAX);
        if high >= low {
            ranges.push((low, high));
            low = high.saturating_add(1);
        }
    }
    ranges
}

/// The shade of `count` among `ranges`, `None` for 0 or beyond them.
pub(super) fn shade_of(ranges: &[(u64, u64)], count: u64) -> Option<usize> {
    ranges
        .iter()
        .position(|(low, high)| (*low..=*high).contains(&count))
}

/// The colour of shade `index` of `ranges`: from near the background to
/// `color` itself for the darkest.
pub(super) fn shade_color(background: Color32, color: Color32, index: usize, of: usize) -> Color32 {
    let share = (index + 1) as f32 / of.max(1) as f32;
    background.lerp_to_gamma(color, share)
}

/// The legend: a block per shade, named with its counts.
pub(super) fn shade_legend(
    ranges: &[(u64, u64)],
    background: Color32,
    color: Color32,
) -> Vec<LegendEntry> {
    ranges
        .iter()
        .enumerate()
        .map(|(index, range)| LegendEntry {
            sample: LegendSample::Block {
                color: shade_color(background, color, index, ranges.len()),
                pattern: FillPattern::Solid,
            },
            name: range_name(*range),
        })
        .collect()
}

/// "1 value per cell", "2 to 5 values per cell".
pub(super) fn range_name((low, high): (u64, u64)) -> String {
    use crate::ui::number_text::grouped;
    match (low, high) {
        (1, 1) => "1 value per cell".to_owned(),
        (low, high) if low == high => format!("{} values per cell", grouped(low)),
        (low, high) => format!("{} to {} values per cell", grouped(low), grouped(high)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shades_divide_the_counts_without_gaps_or_overlaps() {
        assert!(shade_ranges(0).is_empty());
        assert_eq!(shade_ranges(1), [(1, 1)]);
        assert_eq!(shade_ranges(12), [(1, 3), (4, 6), (7, 9), (10, 12)]);
        assert_eq!(shade_ranges(5), [(1, 2), (3, 3), (4, 4), (5, 5)]);
        assert_eq!(
            shade_ranges(u64::MAX).last().map(|one| one.1),
            Some(u64::MAX)
        );
        for top in 1..200 {
            let ranges = shade_ranges(top);
            for count in 1..=top {
                assert!(shade_of(&ranges, count).is_some(), "{top}: {count}");
            }
            assert_eq!(shade_of(&ranges, 0), None);
            assert_eq!(shade_of(&ranges, top), Some(ranges.len() - 1));
        }
    }

    #[test]
    fn the_darkest_shade_is_the_colour_and_ranges_are_named() {
        let palette = crate::ui::NEUTRAL_VIOLET;
        let (background, color) = (palette.background, palette.series[0]);
        assert_eq!(shade_color(background, color, 3, 4), color);
        assert_ne!(shade_color(background, color, 0, 4), color);
        assert_eq!(range_name((1, 1)), "1 value per cell");
        assert_eq!(range_name((4, 4)), "4 values per cell");
        assert_eq!(range_name((1, 2_500)), "1 to 2,500 values per cell");
    }
}
