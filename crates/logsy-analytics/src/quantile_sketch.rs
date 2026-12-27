use crate::sketch_store::SketchStore;
use crate::{AggregationLimits, Quantile};

/// A DDSketch quantile sketch (Masson, Rim and Lee, VLDB 2019) with a
/// relative accuracy α: positive values go to bin ⌈log_γ x⌉ with
/// γ = (1 + α) / (1 − α), negative values likewise by magnitude, and zero
/// (and magnitudes below `f64::MIN_POSITIVE`) to a zero count. A bin's
/// estimate 2γ^i / (γ + 1) is within α·x of every value x in it, so the
/// estimate of any quantile is within α of the exact quantile's magnitude,
/// as long as the bins holding it were not collapsed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct QuantileSketch {
    gamma_ln: f64,
    gamma: f64,
    positive: SketchStore,
    negative: SketchStore,
    zeros: u64,
}

impl QuantileSketch {
    pub(crate) fn new(limits: &AggregationLimits) -> Self {
        let alpha = limits.relative_accuracy();
        let gamma = (1.0 + alpha) / (1.0 - alpha);
        Self {
            gamma_ln: gamma.ln(),
            gamma,
            positive: SketchStore::new(limits.max_sketch_bins()),
            negative: SketchStore::new(limits.max_sketch_bins()),
            zeros: 0,
        }
    }

    pub(crate) fn add(&mut self, value: f64) {
        let magnitude = value.abs();
        // Zero, subnormals and (never passed in) NaN count as zero.
        if magnitude.is_nan() || magnitude < f64::MIN_POSITIVE {
            self.zeros = self.zeros.saturating_add(1);
            return;
        }
        // |ln x| ≤ 745 and ln γ ≥ 2e-4, so the index fits an i32.
        let index = (magnitude.ln() / self.gamma_ln).ceil() as i32;
        if value > 0.0 {
            self.positive.add(index);
        } else {
            self.negative.add(index);
        }
    }

    /// Whether some bins were merged because values spanned more than the
    /// bins allow; estimates in the merged range lose the bound.
    pub(crate) fn collapsed(&self) -> bool {
        self.positive.collapsed() || self.negative.collapsed()
    }

    /// The estimate of the value of rank ⌊q·(n−1)⌋ in ascending order.
    pub(crate) fn quantile(&self, q: Quantile) -> Option<f64> {
        let negatives = self.negative.total();
        let count = negatives
            .saturating_add(self.zeros)
            .saturating_add(self.positive.total());
        let last = count.checked_sub(1)?;
        // q ∈ [0, 1], so the product lies in [0, last].
        let rank = (q.value() * last as f64).floor() as u64;
        if rank < negatives {
            // Ascending values are descending magnitudes.
            let index = self.negative.index_at_rank_descending(rank)?;
            return Some(-self.estimate(index));
        }
        let rank = rank - negatives;
        if rank < self.zeros {
            return Some(0.0);
        }
        let index = self.positive.index_at_rank(rank - self.zeros)?;
        Some(self.estimate(index))
    }

    fn estimate(&self, index: i32) -> f64 {
        2.0 * (f64::from(index) * self.gamma_ln).exp() / (self.gamma + 1.0)
    }
}
