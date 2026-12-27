//! Shared helpers: building samples and running an aggregation.

use std::fmt::Display;
use std::time::Duration;

use logsy_analytics::{AggregationLimits, MetricSample, MetricValue, TimeBuckets};
use logsy_model::{
    ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance, SourceId,
};
use logsy_parser::{ParsedTimestamp, TimestampNormalizer, UtcTimestamp};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// 2026-03-01 00:00:00 UTC.
pub const BASE_SECONDS: i64 = 1_772_323_200;

/// The instant `ms` milliseconds after [`BASE_SECONDS`].
pub fn at_ms(ms: i64) -> UtcTimestamp {
    let seconds = BASE_SECONDS + ms.div_euclid(1000);
    let nanos = u32::try_from(ms.rem_euclid(1000) * 1_000_000).unwrap_or_default();
    must(
        UtcTimestamp::from_unix(seconds, nanos).ok_or("out of range"),
        "instant",
    )
}

/// A sample at `ms`, from line `line` of source 1, whose event spans 100
/// bytes per line and whose value is the bytes 10..12 of it.
pub fn sample(ms: i64, value: MetricValue, line: u64) -> MetricSample {
    let start = line * 100;
    let span = |from: u64, to: u64| {
        must(
            ByteSpan::new(ByteOffset::new(from), ByteOffset::new(to)),
            "span",
        )
    };
    let event = EventRef::new(
        Provenance::new(
            SourceId::from_raw(1),
            FileGeneration::FIRST,
            span(start, start + 99),
        ),
        must(LineRange::new(line + 1, 1), "lines"),
    );
    let timestamp = must(
        TimestampNormalizer::new(None, None).normalize(ParsedTimestamp::Utc(at_ms(ms))),
        "normalize",
    );
    MetricSample {
        event,
        timestamp,
        value,
        value_span: span(start + 10, start + 12),
    }
}

/// Buckets of `width_ms` from the base to `end_ms` after it.
pub fn buckets(end_ms: i64, width_ms: u64, limits: &AggregationLimits) -> TimeBuckets {
    must(
        TimeBuckets::new(
            at_ms(0),
            at_ms(end_ms),
            Duration::from_millis(width_ms),
            limits,
        ),
        "buckets",
    )
}

/// A deterministic pseudo-random sequence in [0, 1) (64-bit LCG).
pub struct Lcg(pub u64);

impl Lcg {
    pub fn next_unit(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Value bins from `lower` to `upper` in `count` bins, with default limits.
pub fn bins(lower: f64, upper: f64, count: usize) -> logsy_analytics::ValueBins {
    must(
        logsy_analytics::ValueBins::new(
            lower,
            upper,
            count,
            &logsy_analytics::DistributionLimits::default(),
        ),
        "bins",
    )
}
