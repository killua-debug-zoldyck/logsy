//! The ticks of a value axis: for counts, 0 and round steps up to the
//! largest count; for any numbers, round steps around the lowest and
//! highest, with labels that show as many decimals as the step needs.

/// Ticks from 0 in steps of 1, 2 or 5 times a power of ten, at most `most`
/// of them (at least two), the last at or above `max`. The last is where
/// the axis ends; it is `u64::MAX` when no round step above `max` fits.
pub fn value_ticks(max: u64, most: usize) -> Vec<u64> {
    let most = u128::try_from(most.max(2)).unwrap_or(u128::MAX);
    let max = u128::from(max).max(1);
    // In u128: 5 * 10^19 is the largest step needed, and it fits.
    let steps = (0..20).flat_map(|power| [1, 2, 5].map(|times| times * 10_u128.pow(power)));
    let Some((step, count)) = steps
        .map(|step| (step, max.div_ceil(step)))
        .find(|(_, count)| *count < most)
    else {
        return vec![0, u64::MAX];
    };
    (0..=count)
        .map(|index| u64::try_from(index * step).unwrap_or(u64::MAX))
        .collect()
}

/// Ticks in steps of 1, 2 or 5 times a power of ten, at most `most` of them
/// (at least two), from at or below `low` to at or above `high`; a single
/// value gets a range around it. Empty unless `low <= high`, both finite.
/// Ticks beyond the largest float are the largest float.
pub fn number_ticks(low: f64, high: f64, most: usize) -> Vec<f64> {
    if !(low.is_finite() && high.is_finite() && low <= high) {
        return Vec::new();
    }
    let (low, high) = if low == high {
        let around = (low.abs() / 2.0).max(0.5);
        (low - around, high + around)
    } else {
        (low, high)
    };
    let most = most.max(2) as f64;
    // Halves, so that the span of the widest range is finite.
    let span = high / 2.0 - low / 2.0;
    let mut power = (span / most).log10().floor() as i32 - 1;
    loop {
        for times in [1.0, 2.0, 5.0] {
            let step = times * 10f64.powi(power);
            if !step.is_finite() {
                return vec![low, high];
            }
            let first = (low / step).floor();
            let last = (high / step).ceil();
            if last - first + 1.0 <= most {
                let count = (last - first) as usize;
                return (0..=count)
                    .map(|index| ((first + index as f64) * step).clamp(-f64::MAX, f64::MAX))
                    .collect();
            }
        }
        power += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_ticks_go_round_from_below_the_lowest_to_above_the_highest() {
        assert_eq!(number_ticks(0.0, 10.0, 6), [0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        // Never more than asked for: six ticks of 2 do not fit in five.
        assert_eq!(number_ticks(0.0, 10.0, 5), [0.0, 5.0, 10.0]);
        for most in 2..12 {
            assert!(number_ticks(-3.7, 81.2, most).len() <= most, "{most}");
        }
        assert_eq!(
            number_ticks(-5.0, 37.0, 6),
            [-10.0, 0.0, 10.0, 20.0, 30.0, 40.0]
        );
        let small = number_ticks(0.001, 0.0042, 5);
        assert_eq!(small.len(), 5, "{small:?}");
        assert!((small[0] - 0.001).abs() < 1e-12 && (small[4] - 0.005).abs() < 1e-12);
        // One value: a range around it.
        let one = number_ticks(3.2, 3.2, 5);
        assert!(
            one.len() >= 2 && one[0] < 3.2 && 3.2 < one[one.len() - 1],
            "{one:?}"
        );
        let zero = number_ticks(0.0, 0.0, 5);
        assert!(
            zero.len() >= 2 && zero[0] < 0.0 && 0.0 < zero[zero.len() - 1],
            "{zero:?}"
        );
        // The ends of i64, and beyond: few, finite, rising.
        for (low, high) in [(-9.3e18, 9.3e18), (-f64::MAX, f64::MAX), (1e-300, 2e-300)] {
            let huge = number_ticks(low, high, 6);
            assert!((2..=6).contains(&huge.len()), "{huge:?}");
            assert!(huge.iter().all(|tick| tick.is_finite()));
            assert!(huge.windows(2).all(|pair| pair[0] < pair[1]), "{huge:?}");
            assert!(huge[0] <= low && high <= huge[huge.len() - 1], "{huge:?}");
        }
        assert!(number_ticks(f64::NAN, 1.0, 5).is_empty());
        assert!(number_ticks(2.0, 1.0, 5).is_empty());
    }

    #[test]
    fn value_ticks_for_0_1_and_u64_max() {
        assert_eq!(value_ticks(0, 5), [0, 1]);
        assert_eq!(value_ticks(1, 5), [0, 1]);
        assert_eq!(value_ticks(7, 5), [0, 2, 4, 6, 8]);
        assert_eq!(value_ticks(10, 5), [0, 5, 10]);
        assert_eq!(value_ticks(1_234, 6), [0, 500, 1_000, 1_500]);
        assert_eq!(value_ticks(3, 1), [0, 5]);
        let huge = value_ticks(u64::MAX, 6);
        assert!(huge.len() <= 6 && huge.len() >= 2, "{huge:?}");
        assert_eq!(huge.last(), Some(&u64::MAX));
        assert!(huge.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
