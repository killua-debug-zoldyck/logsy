//! Extraction over synthetic `log-gen` output, checked against the
//! generator's ground truth.

use log_gen::{GeneratorConfig, write_file};
use logsy_analytics::{MetricSourceOutcome, MetricValue};
use logsy_model::CancellationToken;

use crate::support::{Source, TempPath, bytes_at, extract, field_metric, must, timed_profile};

#[test]
fn every_generated_record_yields_one_exactly_linked_sample() {
    let config = GeneratorConfig {
        seed: 11,
        target_bytes: 64 * 1024,
        multiline_per_mille: 100,
        long_line_per_mille: 0,
        malformed_per_mille: 0,
        out_of_order_per_mille: 0,
        ..GeneratorConfig::default()
    };
    let path = TempPath::new("log-gen");
    must(write_file(&config, path.path()), "generate");
    let profile = timed_profile();
    let (samples, reports) = extract(
        &[Source::new(path.path(), &profile)],
        &field_metric("processing_time"),
        &CancellationToken::new(),
        None,
    );
    let Ok(MetricSourceOutcome::Extracted(counts)) = reports[0].result else {
        panic!("{:?}", reports[0].result);
    };
    assert!(counts.records > 100, "{counts:?}");
    assert_eq!(counts.samples, counts.records, "{counts:?}");
    assert_eq!(samples.len() as u64, counts.samples);

    for (index, sample) in samples.iter().enumerate() {
        let expected_ms = config.start_unix_ms + index as u64 * u64::from(config.interval_ms);
        let instant = sample.timestamp.instant();
        let actual_ms =
            instant.unix_seconds() as u64 * 1000 + u64::from(instant.subsec_nanos() / 1_000_000);
        assert_eq!(actual_ms, expected_ms, "sample {index}");

        let text = String::from_utf8(bytes_at(path.path(), sample.value_span)).expect("UTF-8");
        assert_eq!(
            MetricValue::Integer(text.parse().expect("digits")),
            sample.value
        );
        let event = bytes_at(path.path(), sample.event.span());
        assert!(event.starts_with(b"20"), "sample {index}");
    }
}
