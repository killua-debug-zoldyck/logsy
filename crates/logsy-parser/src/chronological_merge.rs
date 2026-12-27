use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::{MergeConfig, Mergeable, Placement, UtcTimestamp};

/// Merges the events of several sources into one timeline.
///
/// Each source is assumed roughly in time order. The merge reads sources
/// lazily and holds events until no source can still produce an earlier
/// in-window one:
///
/// - **Order:** by time, then by the source's position in the input, then
///   by file order, so equal timestamps break ties stably and the result
///   does not depend on how input arrives.
/// - **Reorder window:** an event at most the window behind the latest
///   event of its source is re-sorted silently.
/// - **Late events:** one further behind is flagged
///   [`Placement::OutOfOrder`] and keeps its true time. It is placed at that
///   time when the merge has not yet passed it, and otherwise emitted at
///   once, still carrying its time; it is never dropped.
/// - **Untimed events** follow the previous event of their source;
///   leading ones come first. They are flagged [`Placement::Untimed`].
/// - **Bounded memory:** at most
///   [`max_buffered_events`](MergeConfig::max_buffered_events) events are
///   held. When full, the earliest is released, and an event that then
///   arrives earlier than what was released is flagged out of order.
///
/// Sources are plain iterators of anything [`Mergeable`], such as
/// [`TimedEvent`](crate::TimedEvent): read errors and cancellation belong to
/// the caller, who can stop iterating at any time.
pub struct ChronologicalMerge<I: Iterator> {
    sources: Vec<SourceState<I>>,
    pending: BinaryHeap<Reverse<Pending<I::Item>>>,
    window: std::time::Duration,
    capacity: usize,
    /// The latest time emitted so far.
    emitted: Option<UtcTimestamp>,
}

struct SourceState<I> {
    events: I,
    exhausted: bool,
    /// The latest time read from this source.
    latest: Option<UtcTimestamp>,
    /// The time an untimed event of this source is placed at: that of the
    /// event before it.
    previous: Option<UtcTimestamp>,
    next_sequence: u64,
}

struct Pending<E> {
    /// The time the event is ordered by; `None` sorts first.
    key: Option<UtcTimestamp>,
    rank: usize,
    sequence: u64,
    late: bool,
    event: E,
}

impl<E> Pending<E> {
    /// The merge order: time, then source, then file order. Source and file
    /// order are unique, so no two pending events compare equal.
    fn order(&self) -> (Option<UtcTimestamp>, usize, u64) {
        (self.key, self.rank, self.sequence)
    }
}

impl<E> PartialEq for Pending<E> {
    fn eq(&self, other: &Self) -> bool {
        self.order() == other.order()
    }
}

impl<E> Eq for Pending<E> {}

impl<E> PartialOrd for Pending<E> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<E> Ord for Pending<E> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.order().cmp(&other.order())
    }
}

impl<I: Iterator<Item: Mergeable>> ChronologicalMerge<I> {
    /// A merge of `sources`, whose order sets the tie-break between equal
    /// timestamps.
    pub fn new(sources: Vec<I>, config: MergeConfig) -> Self {
        Self {
            sources: sources
                .into_iter()
                .map(|events| SourceState {
                    events,
                    exhausted: false,
                    latest: None,
                    previous: None,
                    next_sequence: 0,
                })
                .collect(),
            pending: BinaryHeap::new(),
            window: config.window().duration(),
            capacity: config.max_buffered_events(),
            emitted: None,
        }
    }

    /// The time below which a source can no longer produce an in-window
    /// event; `None` before its first timed event.
    fn watermark(&self, source: &SourceState<I>) -> Option<UtcTimestamp> {
        source
            .latest
            .map(|latest| latest.saturating_sub(self.window))
    }

    /// Whether every source still being read has passed `key`.
    fn releasable(&self, key: Option<UtcTimestamp>) -> bool {
        self.sources
            .iter()
            .filter(|source| !source.exhausted)
            .all(|source| self.watermark(source).is_some_and(|mark| Some(mark) >= key))
    }

    /// The live source furthest behind, which must be read before anything
    /// later can be released.
    fn laggard(&self) -> Option<usize> {
        self.sources
            .iter()
            .enumerate()
            .filter(|(_, source)| !source.exhausted)
            .min_by_key(|(rank, source)| (self.watermark(source), *rank))
            .map(|(rank, _)| rank)
    }

    fn read(&mut self, rank: usize) {
        let window = self.window;
        let Some(source) = self.sources.get_mut(rank) else {
            return;
        };
        let Some(event) = source.events.next() else {
            source.exhausted = true;
            return;
        };
        let sequence = source.next_sequence;
        source.next_sequence = sequence.saturating_add(1);
        let (key, late) = match event.timestamp() {
            Some(time) => {
                let late = source
                    .latest
                    .is_some_and(|latest| time < latest.saturating_sub(window));
                source.latest = source.latest.max(Some(time));
                source.previous = Some(time);
                (Some(time), late)
            }
            None => (source.previous, false),
        };
        self.pending.push(Reverse(Pending {
            key,
            rank,
            sequence,
            late,
            event,
        }));
    }

    fn emit(&mut self, pending: Pending<I::Item>) -> <I::Item as Mergeable>::Merged {
        let placement = match pending.event.timestamp() {
            None => Placement::Untimed,
            Some(time) => {
                let passed = self.emitted.is_some_and(|emitted| time < emitted);
                self.emitted = self.emitted.max(Some(time));
                if pending.late || passed {
                    Placement::OutOfOrder
                } else {
                    Placement::InOrder
                }
            }
        };
        pending.event.placed(placement, pending.key)
    }

    /// Gives the sources back, for example to ask each how it ended. Events
    /// not emitted yet are dropped.
    pub fn into_sources(self) -> Vec<I> {
        self.sources
            .into_iter()
            .map(|source| source.events)
            .collect()
    }
}

impl<I: Iterator<Item: Mergeable>> Iterator for ChronologicalMerge<I> {
    type Item = <I::Item as Mergeable>::Merged;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(Reverse(top)) = self.pending.peek()
                && (self.pending.len() >= self.capacity || self.releasable(top.key))
            {
                let Reverse(top) = self.pending.pop()?;
                return Some(self.emit(top));
            }
            match self.laggard() {
                Some(rank) => self.read(rank),
                None => {
                    let Reverse(top) = self.pending.pop()?;
                    return Some(self.emit(top));
                }
            }
        }
    }
}
