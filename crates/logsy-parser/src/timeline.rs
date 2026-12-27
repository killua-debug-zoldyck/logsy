use std::fmt;
use std::ops::Range;

use logsy_model::SourceId;
use logsy_search::grouped_digits;

use crate::timeline_filter::HiddenBy;
use crate::{
    Nearest, NearestInSource, TimelineEntry, TimelineSourceReport, UntimedCounts, UtcTimestamp,
};

/// The events of several sources as one list by time, for a view that
/// draws any part of it.
///
/// Events are ordered by time, then by the order of the sources, then by
/// their place in the file. One far out of order stands at its true time and
/// is flagged; one without a time follows the event before it in its source.
///
/// It holds one [`TimelineEntry`] per shown event, at most the cap, and no
/// text. Read the text of the rows on screen with
/// `logsy_io::read_text_prefix` and the entry's span.
#[derive(Debug)]
pub struct Timeline {
    entries: Vec<TimelineEntry>,
    /// The indexes of each source's entries that have a time, in order, for
    /// lookups by time: 4 bytes each.
    timed: Vec<Vec<u32>>,
    sources: Vec<(SourceId, String)>,
    counts: TimelineCounts,
    reports: Vec<TimelineSourceReport>,
}

/// What a timeline holds and what it leaves out. `shown` and the counts of
/// `hidden` add up to `events`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimelineCounts {
    /// Every event read.
    pub events: u64,
    /// Events that no filter hides, including those beyond the cap.
    pub shown: u64,
    /// Events that a filter hides.
    pub hidden: HiddenCounts,
    /// Events without a usable time, hidden ones included.
    pub untimed: UntimedCounts,
    /// Events flagged as out of order, hidden ones included.
    pub out_of_order: u64,
    /// Events longer than the read limit, of which only the beginning was
    /// searched by the text filter, hidden ones included.
    pub truncated: u64,
}

/// Hidden events by filter. An event that several filters hide is counted
/// under the first one, in the order of the fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HiddenCounts {
    /// By the source filter.
    pub source: u64,
    /// By the time filter.
    pub time: u64,
    /// By the severity filter.
    pub severity: u64,
    /// By the text filter.
    pub text: u64,
}

impl HiddenCounts {
    pub(crate) fn add(&mut self, filter: HiddenBy) {
        match filter {
            HiddenBy::Source => self.source += 1,
            HiddenBy::Time => self.time += 1,
            HiddenBy::Severity => self.severity += 1,
            HiddenBy::Text => self.text += 1,
        }
    }
}

/// The data of the notice a view shows for as long as a timeline is cut at
/// its cap. It is never cut silently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineNotice {
    /// Entries kept: the earliest ones.
    pub shown: u64,
    /// Events that no filter hides.
    pub total: u64,
}

impl fmt::Display for TimelineNotice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "showing the first {} of {} events — narrow the time range or the filters",
            grouped_digits(self.shown),
            grouped_digits(self.total)
        )
    }
}

impl Timeline {
    /// A timeline of sorted `entries`, whose ranks are indexes into
    /// `sources`.
    pub(crate) fn new(
        entries: Vec<TimelineEntry>,
        sources: Vec<(SourceId, String)>,
        counts: TimelineCounts,
        reports: Vec<TimelineSourceReport>,
    ) -> Self {
        let mut timed = vec![Vec::new(); sources.len()];
        // The cap is far below u32::MAX.
        for (index, entry) in (0_u32..).zip(&entries) {
            if entry.timestamp().is_some()
                && let Some(of_source) = timed.get_mut(entry.rank as usize)
            {
                of_source.push(index);
            }
        }
        Self {
            entries,
            timed,
            sources,
            counts,
            reports,
        }
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Entry `index`, or `None` beyond the last.
    pub fn entry(&self, index: usize) -> Option<&TimelineEntry> {
        self.entries.get(index)
    }

    /// The entries of `rows` that exist, for a virtual list.
    pub fn window(&self, rows: Range<usize>) -> &[TimelineEntry] {
        let end = rows.end.min(self.entries.len());
        self.entries.get(rows.start..end).unwrap_or_default()
    }

    /// The index of the first entry at or after `time`, or
    /// [`len`](Self::len) if there is none.
    pub fn first_at_or_after(&self, time: UtcTimestamp) -> usize {
        self.entries
            .partition_point(|entry| entry.position < Some(time))
    }

    /// The label of the source of `entry`, which must be of this timeline.
    pub fn label(&self, entry: &TimelineEntry) -> &str {
        self.sources
            .get(entry.rank as usize)
            .map(|(_, label)| label.as_str())
            .unwrap_or_default()
    }

    /// What is shown, hidden and without a time.
    pub fn counts(&self) -> TimelineCounts {
        self.counts
    }

    /// The notice to show, if there are more events than the cap.
    pub fn notice(&self) -> Option<TimelineNotice> {
        let shown = self.entries.len() as u64;
        (self.counts.shown > shown).then_some(TimelineNotice {
            shown,
            total: self.counts.shown,
        })
    }

    /// The event nearest to `time` in each source, in the order of the inputs,
    /// to show several raw logs at one moment. Only entries of this timeline
    /// are considered, so for the whole logs build it without filters.
    ///
    /// An event out of order counts at its true time, and one without a time
    /// never counts. Of several events at `time` itself, the first is found;
    /// of two as near before as after, the one before; of several at the same
    /// time, the one closest in the list.
    ///
    /// It searches the entries in memory, reads nothing, and takes time
    /// logarithmic in their number for each source.
    pub fn nearest(&self, time: UtcTimestamp) -> Vec<NearestInSource> {
        self.sources
            .iter()
            .zip(&self.timed)
            .map(|((source, _), timed)| NearestInSource {
                source: *source,
                nearest: self.nearest_of(timed, time),
            })
            .collect()
    }

    fn nearest_of(&self, timed: &[u32], time: UtcTimestamp) -> Nearest {
        let at = |index: &u32| {
            let index = *index as usize;
            Some((index, self.entries.get(index)?.timestamp()?))
        };
        let split = timed.partition_point(|index| at(index).is_some_and(|(_, at)| at < time));
        let before = split.checked_sub(1).and_then(|last| timed.get(last));
        let after = timed.get(split);
        // The one before comes first, so it wins a tie.
        let nearest = [before, after]
            .into_iter()
            .flatten()
            .filter_map(at)
            .map(|(index, at)| (index, at.distance(time)))
            .min_by_key(|(_, distance)| *distance);
        let is_cut = self.notice().is_some();
        let Some((index, distance)) = nearest else {
            return if is_cut {
                Nearest::Unknown
            } else {
                Nearest::NoTimedEvents
            };
        };
        // Events beyond the cap are at the last kept time or later.
        let last = self.entries.last().and_then(|last| last.position);
        let may_be_nearer = |from: UtcTimestamp| from < time || from.distance(time) < distance;
        Nearest::Event {
            index,
            distance,
            beyond_cap: is_cut && last.is_none_or(may_be_nearer),
        }
    }

    /// How reading each source ended, in the order of the inputs.
    pub fn reports(&self) -> &[TimelineSourceReport] {
        &self.reports
    }
}
