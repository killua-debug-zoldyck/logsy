use std::ops::Range;
use std::time::Duration;

use logsy_parser::{TimeRange, UtcTimestamp};

use crate::{AggregationError, AggregationLimits, MAX_BUCKET_WIDTH, MIN_BUCKET_WIDTH};

const NANOS_PER_SECOND: i128 = 1_000_000_000;

/// A validated division of the time range `[start, end)` into consecutive
/// half-open buckets of one width, aligned to `start`; the last bucket ends
/// at `end` and may be shorter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeBuckets {
    start: i128,
    end: i128,
    width: i128,
    len: usize,
}

impl TimeBuckets {
    /// Buckets of `width` covering `[start, end)`.
    ///
    /// # Errors
    ///
    /// Returns [`AggregationError::EmptyRange`] if `end` is not after
    /// `start`, [`AggregationError::WidthOutOfRange`] for a width outside
    /// `MIN_BUCKET_WIDTH..=MAX_BUCKET_WIDTH`, and
    /// [`AggregationError::TooManyBuckets`] if the range needs more buckets
    /// than `limits` allow.
    pub fn new(
        start: UtcTimestamp,
        end: UtcTimestamp,
        width: Duration,
        limits: &AggregationLimits,
    ) -> Result<Self, AggregationError> {
        let (start, end) = (nanos(start), nanos(end));
        if end <= start {
            return Err(AggregationError::EmptyRange);
        }
        if !(MIN_BUCKET_WIDTH..=MAX_BUCKET_WIDTH).contains(&width) {
            return Err(AggregationError::WidthOutOfRange {
                width,
                min: MIN_BUCKET_WIDTH,
                max: MAX_BUCKET_WIDTH,
            });
        }
        // At most a leap year in nanoseconds: fits easily.
        let width = width.as_nanos() as i128;
        let needed = (end - start + width - 1) / width;
        let limit = limits.max_buckets();
        match usize::try_from(needed) {
            Ok(len) if len <= limit => Ok(Self {
                start,
                end,
                width,
                len,
            }),
            _ => Err(AggregationError::TooManyBuckets {
                needed: u64::try_from(needed).unwrap_or(u64::MAX),
                limit,
            }),
        }
    }

    /// The number of buckets.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there are no buckets; never true for a validated range.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The start (included) and end (excluded) of bucket `index`, or `None`
    /// past the last bucket.
    pub fn range(&self, index: usize) -> Option<(UtcTimestamp, UtcTimestamp)> {
        if index >= self.len {
            return None;
        }
        let from = self.start + self.width * index as i128;
        let to = (from + self.width).min(self.end);
        Some((instant(from)?, instant(to)?))
    }

    /// The stretch of time that the buckets of `indexes` cover together, for
    /// example as the time filter of a timeline; `None` if there is none or
    /// one is past the last bucket.
    pub fn time_range(&self, indexes: Range<usize>) -> Option<TimeRange> {
        let last = indexes.end.checked_sub(1)?;
        let (start, _) = self.range(indexes.start)?;
        let (_, end) = self.range(last)?;
        TimeRange::new(start, end).ok()
    }

    /// The bucket containing `at`, or `None` outside `[start, end)`.
    pub fn index_of(&self, at: UtcTimestamp) -> Option<usize> {
        let at = nanos(at);
        if at < self.start || at >= self.end {
            return None;
        }
        usize::try_from((at - self.start) / self.width).ok()
    }
}

fn nanos(at: UtcTimestamp) -> i128 {
    i128::from(at.unix_seconds()) * NANOS_PER_SECOND + i128::from(at.subsec_nanos())
}

fn instant(nanos: i128) -> Option<UtcTimestamp> {
    let seconds = i64::try_from(nanos.div_euclid(NANOS_PER_SECOND)).ok()?;
    let subsec = u32::try_from(nanos.rem_euclid(NANOS_PER_SECOND)).ok()?;
    UtcTimestamp::from_unix(seconds, subsec)
}
