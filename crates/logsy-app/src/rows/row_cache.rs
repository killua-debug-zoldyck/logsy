use std::collections::BTreeMap;

use crate::{Row, RowEnd, RowLimits};

/// The rows of one file generation that were read, bounded in rows and in
/// memory. Beyond the bounds, the rows farthest from the window go first.
#[derive(Debug)]
pub(super) struct RowCache {
    limits: RowLimits,
    /// By the first byte of their line.
    rows: BTreeMap<u64, Row>,
    cost: usize,
}

impl RowCache {
    pub(super) fn new(limits: RowLimits) -> Self {
        Self {
            limits,
            rows: BTreeMap::new(),
            cost: 0,
        }
    }

    pub(super) fn get(&self, start: u64) -> Option<&Row> {
        self.rows.get(&start)
    }

    /// The row whose line ends where the one at `start` begins.
    pub(super) fn before(&self, start: u64) -> Option<&Row> {
        let (_, row) = self.rows.range(..start).next_back()?;
        (row.next() == Some(start)).then_some(row)
    }

    /// The row whose line holds byte `offset`, or ends there as the last one.
    pub(super) fn with(&self, offset: u64) -> Option<&Row> {
        let (_, row) = self.rows.range(..=offset).next_back()?;
        let holds = match row.end() {
            RowEnd::NextLine(next) => offset < next.get(),
            RowEnd::EndOfSource(end) => offset <= end.get(),
            RowEnd::Unknown => row
                .source_offset(row.text().len())
                .is_some_and(|end| offset <= end.get()),
        };
        holds.then_some(row)
    }

    /// Adds `rows`, in place of older versions of the same lines. A line
    /// number that was known stays known.
    pub(super) fn insert(&mut self, rows: Vec<Row>, window_at: u64) {
        for mut row in rows {
            let start = row.start().get();
            if let Some(old) = self.rows.remove(&start) {
                self.cost -= old.cost();
                row.line = row.line.or(old.line);
            }
            self.cost += row.cost();
            self.rows.insert(start, row);
        }
        while self.rows.len() > self.limits.cache_rows() || self.cost > self.limits.cache_bytes() {
            let distance = |start: Option<&u64>| start.map_or(0, |start| start.abs_diff(window_at));
            let first = distance(self.rows.keys().next());
            let last = distance(self.rows.keys().next_back());
            let farthest = if first > last {
                self.rows.pop_first()
            } else {
                self.rows.pop_last()
            };
            match farthest {
                Some((_, row)) => self.cost -= row.cost(),
                None => break,
            }
        }
    }

    pub(super) fn clear(&mut self) {
        self.rows.clear();
        self.cost = 0;
    }

    pub(super) fn len(&self) -> usize {
        self.rows.len()
    }

    pub(super) fn cost(&self) -> usize {
        self.cost
    }
}
