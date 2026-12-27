use std::borrow::Borrow;
use std::cmp::Ordering;

use crate::metric_order::compare;
use crate::{MetricSample, TimeBuckets};

/// A series reduced for display: for every bucket, the sample with
/// its smallest value and the one with its largest, in time order.
///
/// The points are the original samples, with their exact source links, so
/// a spike is never smoothed away and can be opened. They are for drawing
/// only: count, mean and quantiles must come from the full data
/// ([`MetricAggregator`](crate::MetricAggregator)), never from the points.
#[derive(Clone, Debug, PartialEq)]
pub struct DownsampledSeries {
    points: Vec<MetricSample>,
    input_count: u64,
    outside_range: u64,
}

impl DownsampledSeries {
    /// The kept samples, in time order: at most two per bucket (one when a
    /// single sample is both the minimum and the maximum).
    pub fn points(&self) -> &[MetricSample] {
        &self.points
    }

    /// The samples read, in the range or not.
    pub fn input_count(&self) -> u64 {
        self.input_count
    }

    /// Samples whose time was outside the buckets' range.
    pub fn outside_range(&self) -> u64 {
        self.outside_range
    }
}

/// Reduces `samples`, in any order, to each bucket's minimum and maximum
/// sample (the first sample reaching each, on ties).
///
/// The samples are read once and not kept, so a streamed series of any
/// length is reduced in memory proportional to the number of buckets.
pub fn downsample_extrema<S: Borrow<MetricSample>>(
    samples: impl IntoIterator<Item = S>,
    buckets: TimeBuckets,
) -> DownsampledSeries {
    let mut downsampler = ExtremaDownsampler::new(buckets);
    for sample in samples {
        downsampler.add(sample.borrow());
    }
    downsampler.finish()
}

/// [`downsample_extrema`] one sample at a time, for samples that are handed
/// over rather than iterated, such as those of
/// [`extract_metric`](crate::extract_metric). Memory is proportional to the
/// number of buckets.
#[derive(Clone, Debug)]
pub struct ExtremaDownsampler {
    buckets: TimeBuckets,
    extremes: Vec<Option<(MetricSample, MetricSample)>>,
    input_count: u64,
    outside_range: u64,
}

impl ExtremaDownsampler {
    /// A downsampler over `buckets`, with no sample yet.
    pub fn new(buckets: TimeBuckets) -> Self {
        Self {
            extremes: vec![None; buckets.len()],
            buckets,
            input_count: 0,
            outside_range: 0,
        }
    }

    /// Keeps `sample` if it is a minimum or maximum of its bucket so far, or
    /// counts it as outside the range.
    pub fn add(&mut self, sample: &MetricSample) {
        let sample = *sample;
        self.input_count = self.input_count.saturating_add(1);
        let Some(slot) = self
            .buckets
            .index_of(sample.timestamp.instant())
            .and_then(|index| self.extremes.get_mut(index))
        else {
            self.outside_range = self.outside_range.saturating_add(1);
            return;
        };
        match slot {
            None => *slot = Some((sample, sample)),
            Some((min, max)) => {
                if compare(sample.value, min.value) == Ordering::Less {
                    *min = sample;
                }
                if compare(sample.value, max.value) == Ordering::Greater {
                    *max = sample;
                }
            }
        }
    }

    /// The kept samples, in time order.
    pub fn finish(self) -> DownsampledSeries {
        let mut points = Vec::with_capacity(2 * self.extremes.len());
        for (min, max) in self.extremes.into_iter().flatten() {
            let (first, second) = if max.timestamp.instant() < min.timestamp.instant() {
                (max, min)
            } else {
                (min, max)
            };
            points.push(first);
            if second.event != first.event || second.value_span != first.value_span {
                points.push(second);
            }
        }
        DownsampledSeries {
            points,
            input_count: self.input_count,
            outside_range: self.outside_range,
        }
    }
}
