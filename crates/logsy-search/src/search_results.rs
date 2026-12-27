use std::collections::BTreeMap;

use logsy_model::{ByteOffset, ByteSpan, SourceId};

use crate::{CapNotice, ResultCap, SearchMatch, SourceMatch};

/// The matches of a search, capped and in canonical order (by source, then
/// position), with the count of every match found.
///
/// It keeps exactly the first [`ResultCap`] matches in canonical order,
/// whatever order they arrive in, so parallel searches over several sources
/// show the same results every time; matches beyond the cap are counted in
/// [`total`](Self::total) and reported by [`notice`](Self::notice). Memory is
/// bounded by the cap plus a small record per source.
#[derive(Clone, Debug)]
pub struct SearchResults {
    cap: u64,
    sources: BTreeMap<SourceId, SourceResults>,
    shown: u64,
    total: u64,
}

#[derive(Clone, Debug, Default)]
struct SourceResults {
    /// In order.
    kept: Vec<SearchMatch>,
    /// Matches after the last kept one were dropped for the cap, so any
    /// later match of this source is beyond the cap too.
    truncated: bool,
}

impl SearchResults {
    /// Empty results keeping at most `cap` matches.
    pub fn new(cap: ResultCap) -> Self {
        Self {
            cap: cap.get(),
            sources: BTreeMap::new(),
            shown: 0,
            total: 0,
        }
    }

    /// Adds a match: counted always, kept if it is among the first `cap` in
    /// canonical order.
    pub fn insert(&mut self, entry: SourceMatch) {
        self.total = self.total.saturating_add(1);
        let slot = self.sources.entry(entry.source).or_default();
        let position = slot.kept.partition_point(|kept| *kept <= entry.found);
        if slot.truncated && position == slot.kept.len() {
            return;
        }
        slot.kept.insert(position, entry.found);
        self.shown += 1;
        self.trim();
    }

    /// Matches kept for display.
    pub fn shown(&self) -> u64 {
        self.shown
    }

    /// Every match found, including those beyond the cap.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// The "showing N of M" notice, while matches beyond the cap exist.
    pub fn notice(&self) -> Option<CapNotice> {
        (self.total > self.shown).then_some(CapNotice {
            shown: self.shown,
            total: self.total,
        })
    }

    /// The kept matches in canonical order.
    pub fn iter(&self) -> impl Iterator<Item = SourceMatch> + '_ {
        self.sources.iter().flat_map(|(source, slot)| {
            slot.kept.iter().map(|found| SourceMatch {
                source: *source,
                found: *found,
            })
        })
    }

    /// The kept match at `index` in canonical order. Costs one step per
    /// source before it.
    pub fn get(&self, index: u64) -> Option<SourceMatch> {
        let mut remaining = index;
        for (source, slot) in &self.sources {
            let len = slot.kept.len() as u64;
            if remaining < len {
                return slot.kept.get(remaining as usize).map(|found| SourceMatch {
                    source: *source,
                    found: *found,
                });
            }
            remaining -= len;
        }
        None
    }

    /// The index of a kept match in canonical order: the inverse of
    /// [`get`](Self::get). `None` if it is not kept. Costs one step per source
    /// before it.
    pub fn position_of(&self, entry: &SourceMatch) -> Option<u64> {
        let slot = self.sources.get(&entry.source)?;
        let index = slot.kept.binary_search(&entry.found).ok()?;
        let before = self.sources.range(..entry.source);
        let before: usize = before.map(|(_, slot)| slot.kept.len()).sum();
        Some((before + index) as u64)
    }

    /// The distinct lines of `source` that have kept matches, as (line
    /// number, line span) in order: the input of
    /// [`refine_lines`](crate::refine_lines).
    pub fn lines_of(&self, source: SourceId) -> impl Iterator<Item = (u64, ByteSpan)> + '_ {
        let kept = self
            .sources
            .get(&source)
            .map_or(&[][..], |slot| slot.kept.as_slice());
        let mut previous = None;
        kept.iter().filter_map(move |found| {
            (previous.replace(found.line_number) != Some(found.line_number))
                .then_some((found.line_number, found.line))
        })
    }

    /// The first kept match.
    pub fn first(&self) -> Option<SourceMatch> {
        self.iter().next()
    }

    /// The last kept match.
    pub fn last(&self) -> Option<SourceMatch> {
        self.sources.iter().rev().find_map(|(source, slot)| {
            slot.kept.last().map(|found| SourceMatch {
                source: *source,
                found: *found,
            })
        })
    }

    /// The first kept match that starts after `offset` in `source`, or in a
    /// later source.
    pub fn next_after(&self, source: SourceId, offset: ByteOffset) -> Option<SourceMatch> {
        self.sources.range(source..).find_map(|(candidate, slot)| {
            let from = if *candidate == source {
                slot.kept
                    .partition_point(|found| found.matched.start() <= offset)
            } else {
                0
            };
            slot.kept.get(from).map(|found| SourceMatch {
                source: *candidate,
                found: *found,
            })
        })
    }

    /// The last kept match that starts before `offset` in `source`, or in an
    /// earlier source.
    pub fn previous_before(&self, source: SourceId, offset: ByteOffset) -> Option<SourceMatch> {
        self.sources
            .range(..=source)
            .rev()
            .find_map(|(candidate, slot)| {
                let before = if *candidate == source {
                    slot.kept
                        .partition_point(|found| found.matched.start() < offset)
                } else {
                    slot.kept.len()
                };
                let index = before.checked_sub(1)?;
                slot.kept.get(index).map(|found| SourceMatch {
                    source: *candidate,
                    found: *found,
                })
            })
    }

    /// Drops matches from the end of the canonical order until at most `cap`
    /// are kept.
    fn trim(&mut self) {
        while self.shown > self.cap {
            let excess = self.shown - self.cap;
            let Some(slot) = self
                .sources
                .values_mut()
                .rev()
                .find(|slot| !slot.kept.is_empty())
            else {
                return;
            };
            let remove = excess.min(slot.kept.len() as u64);
            slot.kept.truncate(slot.kept.len() - remove as usize);
            slot.truncated = true;
            self.shown -= remove;
        }
    }
}
