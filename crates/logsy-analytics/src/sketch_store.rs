/// The counts of one sign of a quantile sketch: a dense window of at most
/// `max_bins` consecutive bin indexes. When a value falls outside the
/// window and the window cannot grow, the lowest bins are merged into the
/// lowest bin kept, and the store remembers that it collapsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SketchStore {
    counts: Vec<u64>,
    /// The bin index of `counts[0]`.
    offset: i32,
    max_bins: usize,
    collapsed: bool,
    total: u64,
}

impl SketchStore {
    pub(crate) fn new(max_bins: usize) -> Self {
        Self {
            counts: Vec::new(),
            offset: 0,
            max_bins,
            collapsed: false,
            total: 0,
        }
    }

    pub(crate) fn add(&mut self, index: i32) {
        self.total = self.total.saturating_add(1);
        if self.counts.is_empty() {
            self.offset = index;
            self.counts.push(1);
            return;
        }
        let low = i64::from(self.offset);
        let high = low + self.counts.len() as i64 - 1;
        let index = i64::from(index);
        let max_bins = self.max_bins as i64;
        if index > high {
            let new_low = (index - max_bins + 1).max(low);
            self.collapse_below(new_low);
            let grow = usize::try_from(index - i64::from(self.offset) + 1).unwrap_or(0);
            self.counts.resize(grow.max(self.counts.len()), 0);
        } else if index < low {
            if high - index + 1 > max_bins {
                // The window is full upwards: the value joins the lowest bin
                // the window can keep.
                let new_low = high - max_bins + 1;
                self.collapse_below(new_low);
                self.collapsed = true;
                self.counts[0] = self.counts[0].saturating_add(1);
                return;
            }
            let extra = usize::try_from(low - index).unwrap_or(0);
            self.counts.splice(0..0, std::iter::repeat_n(0, extra));
            self.offset = i32::try_from(index).unwrap_or(self.offset);
        }
        let slot = usize::try_from(index - i64::from(self.offset)).unwrap_or(0);
        if let Some(count) = self.counts.get_mut(slot) {
            *count = count.saturating_add(1);
        }
    }

    /// Moves the counts of bins below `new_low` into bin `new_low`, which
    /// becomes the window's first bin.
    fn collapse_below(&mut self, new_low: i64) {
        let low = i64::from(self.offset);
        if new_low <= low {
            return;
        }
        let drop = usize::try_from(new_low - low)
            .unwrap_or(usize::MAX)
            .min(self.counts.len());
        let merged: u64 = self.counts.drain(..drop).sum();
        if merged > 0 {
            self.collapsed = true;
        }
        if self.counts.is_empty() {
            self.counts.push(0);
        }
        self.counts[0] = self.counts[0].saturating_add(merged);
        self.offset = i32::try_from(new_low).unwrap_or(self.offset);
    }

    pub(crate) fn total(&self) -> u64 {
        self.total
    }

    pub(crate) fn collapsed(&self) -> bool {
        self.collapsed
    }

    /// The bin holding the value of 0-based `rank` in ascending index order.
    pub(crate) fn index_at_rank(&self, rank: u64) -> Option<i32> {
        let mut seen = 0u64;
        for (slot, count) in self.counts.iter().enumerate() {
            seen = seen.saturating_add(*count);
            if seen > rank {
                return i32::try_from(i64::from(self.offset) + slot as i64).ok();
            }
        }
        None
    }

    /// The bin holding the value of 0-based `rank` in descending index
    /// order.
    pub(crate) fn index_at_rank_descending(&self, rank: u64) -> Option<i32> {
        self.index_at_rank(self.total.checked_sub(rank)?.checked_sub(1)?)
    }
}

#[cfg(test)]
mod tests {
    use super::SketchStore;

    fn kept(store: &SketchStore) -> u64 {
        store.counts.iter().sum()
    }

    #[test]
    fn the_window_never_exceeds_its_bins_and_keeps_every_count() {
        for order in [1, -1] {
            let mut store = SketchStore::new(16);
            for step in 0..1000 {
                store.add(order * (step % 100) * 7);
                assert!(store.counts.len() <= 16, "order {order}, step {step}");
            }
            assert_eq!(kept(&store), 1000);
            assert_eq!(store.total(), 1000);
            assert!(store.collapsed());
        }
    }

    #[test]
    fn values_within_the_window_do_not_collapse() {
        let mut store = SketchStore::new(16);
        for index in [5, -10, 0, 5, -10] {
            store.add(index);
        }
        assert!(!store.collapsed());
        assert_eq!(store.index_at_rank(0), Some(-10));
        assert_eq!(store.index_at_rank(2), Some(0));
        assert_eq!(store.index_at_rank(4), Some(5));
        assert_eq!(store.index_at_rank(5), None);
        assert_eq!(store.index_at_rank_descending(0), Some(5));
        assert_eq!(store.index_at_rank_descending(4), Some(-10));
    }

    #[test]
    fn a_value_below_a_full_window_joins_its_lowest_bin() {
        let mut store = SketchStore::new(16);
        store.add(100);
        store.add(85);
        store.add(0);
        assert!(store.collapsed());
        assert_eq!(store.index_at_rank(0), Some(85));
        assert_eq!(store.index_at_rank(1), Some(85));
        assert_eq!(store.index_at_rank(2), Some(100));
    }
}
