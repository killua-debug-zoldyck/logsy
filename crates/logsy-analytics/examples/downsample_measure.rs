//! Opt-in, indicative measurement of `downsample_extrema`. Not a
//! benchmark baseline and never run by `cargo test` or CI.
//!
//! ```text
//! cargo run --release --locked -p logsy-analytics --example downsample_measure -- [samples] [buckets]
//! ```
//!
//! Generates `samples` synthetic samples (default 10,000,000) on the fly,
//! one per millisecond, so the series is never held in memory, reduces them
//! to `buckets` buckets (default 2,000) and prints the elapsed time. Measure
//! the peak working set from outside, for example with PowerShell's
//! `Get-Process` while it runs.

use std::error::Error;
use std::time::{Duration, Instant};

use logsy_analytics::{
    AggregationLimits, MetricSample, MetricValue, TimeBuckets, downsample_extrema,
};
use logsy_model::{
    ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance, SourceId,
};
use logsy_parser::{ParsedTimestamp, TimestampNormalizer, UtcTimestamp};

/// 2026-03-01 00:00:00 UTC.
const BASE_SECONDS: i64 = 1_772_323_200;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let count: u64 = args.next().map_or(Ok(10_000_000), |text| text.parse())?;
    let bucket_count: u64 = args.next().map_or(Ok(2_000), |text| text.parse())?;
    if count == 0 || bucket_count == 0 {
        return Err("samples and buckets must be positive".into());
    }

    let start = UtcTimestamp::from_unix(BASE_SECONDS, 0).ok_or("start out of range")?;
    let end_ms = i64::try_from(count)?;
    let end = UtcTimestamp::from_unix(
        BASE_SECONDS + end_ms / 1000,
        ((end_ms % 1000) * 1_000_000) as u32,
    )
    .ok_or("end out of range")?;
    let width = Duration::from_millis(count.div_ceil(bucket_count).max(1));
    let limits = AggregationLimits::new(usize::try_from(bucket_count)?, 0.01, 1024)?;
    let buckets = TimeBuckets::new(start, end, width, &limits)?;

    let mut normalizer = TimestampNormalizer::new(None, None);
    let mut failed = None;
    let samples = (0..count).map_while(|index| match make_sample(index, &mut normalizer) {
        Ok(sample) => Some(sample),
        Err(error) => {
            failed = Some(error);
            None
        }
    });

    let started = Instant::now();
    let reduced = downsample_extrema(samples, buckets);
    let elapsed = started.elapsed();
    if let Some(error) = failed {
        return Err(error);
    }
    println!(
        "{} samples -> {} points in {} buckets: {:.3} s ({:.1} ns per sample, generation included)",
        reduced.input_count(),
        reduced.points().len(),
        buckets.len(),
        elapsed.as_secs_f64(),
        elapsed.as_nanos() as f64 / reduced.input_count().max(1) as f64
    );
    Ok(())
}

fn make_sample(
    index: u64,
    normalizer: &mut TimestampNormalizer<'_>,
) -> Result<MetricSample, Box<dyn Error>> {
    let ms = i64::try_from(index)?;
    let at = UtcTimestamp::from_unix(BASE_SECONDS + ms / 1000, ((ms % 1000) * 1_000_000) as u32)
        .ok_or("time out of range")?;
    let offset = index.checked_mul(100).ok_or("offset overflow")?;
    let span = ByteSpan::new(ByteOffset::new(offset), ByteOffset::new(offset + 99))?;
    let value_span = ByteSpan::new(ByteOffset::new(offset + 10), ByteOffset::new(offset + 12))?;
    // A deterministic, irregular value with occasional spikes.
    let value = (index.wrapping_mul(2_654_435_761) % 1_000) as i64
        + if index.is_multiple_of(99_991) {
            1_000_000
        } else {
            0
        };
    Ok(MetricSample {
        event: EventRef::new(
            Provenance::new(SourceId::from_raw(1), FileGeneration::FIRST, span),
            LineRange::new(index + 1, 1)?,
        ),
        timestamp: normalizer.normalize(ParsedTimestamp::Utc(at))?,
        value: MetricValue::Integer(value),
        value_span,
    })
}
