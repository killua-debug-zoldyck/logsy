//! Exact source links: every sample names its event (byte span and line
//! range) and the original bytes of its value.

use logsy_analytics::MetricValue;
use logsy_model::CancellationToken;
use logsy_parser::UtcTimestamp;

use crate::support::{
    Source, TempPath, bytes_at, capture_metric, extract, field_metric, must, timed_profile,
};

const SOURCE: &str = "2026-03-01 09:15:00.000 INFO ProcessingTime=12ms\n\
2026-03-01 09:15:01.500 WARN slow ProcessingTime=345ms\n\
java.lang.Exception: synthetic\n\
\tat Example.run ProcessingTime=999ms\n\
2026-03-01 09:15:02.000 INFO ProcessingTime=-7ms\r\n";

fn instant(seconds_after_0915: i64, nanos: u32) -> UtcTimestamp {
    // 2026-03-01 09:15:00 UTC.
    let base = 1_772_356_500;
    must(
        UtcTimestamp::from_unix(base + seconds_after_0915, nanos).ok_or("out of range"),
        "instant",
    )
}

#[test]
fn every_sample_links_to_its_event_and_its_value_bytes() {
    let path = TempPath::with_bytes("links", SOURCE.as_bytes());
    let profile = timed_profile();
    let (samples, _) = extract(
        &[Source::new(path.path(), &profile)],
        &field_metric("processing_time"),
        &CancellationToken::new(),
        None,
    );

    let summary: Vec<_> = samples
        .iter()
        .map(|sample| {
            let lines = sample.event.lines();
            (
                String::from_utf8(bytes_at(path.path(), sample.event.span())).expect("UTF-8"),
                (lines.first(), lines.count()),
                String::from_utf8(bytes_at(path.path(), sample.value_span)).expect("UTF-8"),
                sample.value,
                sample.timestamp.instant(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (
                "2026-03-01 09:15:00.000 INFO ProcessingTime=12ms".to_owned(),
                (1, 1),
                "12".to_owned(),
                MetricValue::Integer(12),
                instant(0, 0),
            ),
            // The record spans its stack trace; the first line with a
            // value gives it.
            (
                "2026-03-01 09:15:01.500 WARN slow ProcessingTime=345ms\n\
                 java.lang.Exception: synthetic\n\
                 \tat Example.run ProcessingTime=999ms"
                    .to_owned(),
                (2, 3),
                "345".to_owned(),
                MetricValue::Integer(345),
                instant(1, 500_000_000),
            ),
            (
                "2026-03-01 09:15:02.000 INFO ProcessingTime=-7ms".to_owned(),
                (5, 1),
                "-7".to_owned(),
                MetricValue::Integer(-7),
                instant(2, 0),
            ),
        ]
    );
    for sample in &samples {
        assert!(sample.event.span().start() <= sample.value_span.start());
        assert!(sample.value_span.end() <= sample.event.span().end());
    }
}

#[test]
fn a_value_on_a_continuation_line_links_to_that_line() {
    let text = "2026-03-01 09:15:00.000 ERROR failed\nCaused by: timeout ProcessingTime=30000ms\n";
    let path = TempPath::with_bytes("continuation", text.as_bytes());
    let profile = timed_profile();
    let (samples, _) = extract(
        &[Source::new(path.path(), &profile)],
        &field_metric("processing_time"),
        &CancellationToken::new(),
        None,
    );
    assert_eq!(samples.len(), 1);
    let value_start = text.find("30000").expect("value") as u64;
    assert_eq!(samples[0].value_span.start().get(), value_start);
    assert_eq!(bytes_at(path.path(), samples[0].value_span), b"30000");
}

#[test]
fn utf16_values_link_to_their_original_bytes() {
    let text = "2026-03-01 09:15:00.000 INFO ProcessingTime=42ms\n";
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let path = TempPath::with_bytes("utf16", &bytes);
    let profile = timed_profile();
    let (samples, _) = extract(
        &[Source::new(path.path(), &profile)],
        &field_metric("processing_time"),
        &CancellationToken::new(),
        None,
    );
    assert_eq!(samples.len(), 1);
    assert_eq!(samples[0].value, MetricValue::Integer(42));
    let expected: Vec<u8> = "42".encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(bytes_at(path.path(), samples[0].value_span), expected);
    // The event starts after the byte order mark.
    assert_eq!(samples[0].event.span().start().get(), 2);
}

#[test]
fn capture_metrics_read_floats_with_their_own_pattern() {
    let text = "2026-03-01 09:15:00.000 INFO latency=0.25s\n\
                2026-03-01 09:15:01.000 INFO latency=1e3s\n";
    let path = TempPath::with_bytes("capture", text.as_bytes());
    let profile = timed_profile();
    let (samples, _) = extract(
        &[Source::new(path.path(), &profile)],
        &capture_metric(r"latency=(?<latency>\S+)s", "latency", "float"),
        &CancellationToken::new(),
        None,
    );
    let values: Vec<_> = samples.iter().map(|sample| sample.value).collect();
    assert_eq!(
        values,
        vec![MetricValue::Float(0.25), MetricValue::Float(1000.0)]
    );
    assert_eq!(bytes_at(path.path(), samples[1].value_span), b"1e3");
}
