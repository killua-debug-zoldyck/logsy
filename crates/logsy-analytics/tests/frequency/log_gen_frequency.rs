//! Frequency over synthetic `log-gen` output, checked against counts the
//! test makes itself from the text.

use std::collections::BTreeMap;

use log_gen::{GeneratorConfig, write_file};
use logsy_model::CancellationToken;
use logsy_parser::Severity;

use crate::support::{TempPath, buckets, count, must, profile, query};

#[test]
fn per_bucket_counts_match_an_independent_reading_of_the_text() {
    let config = GeneratorConfig {
        seed: 21,
        target_bytes: 128 * 1024,
        multiline_per_mille: 50,
        long_line_per_mille: 0,
        malformed_per_mille: 0,
        out_of_order_per_mille: 0,
        start_unix_ms: 1_772_356_500_000,
        interval_ms: 37,
        ..GeneratorConfig::default()
    };
    let path = TempPath::new("log-gen");
    must(write_file(&config, path.path()), "generate");
    let text = must(std::fs::read_to_string(path.path()), "read");

    // Reference: every line starting with a digit is an event; its second
    // field is `HH:MM:SS.mmm`, its third the level.
    let mut reference: BTreeMap<u64, (u64, u64, u64)> = BTreeMap::new();
    for line in text.lines().filter(|line| line.starts_with('2')) {
        let mut fields = line.split_whitespace();
        let (_, time, level) = (fields.next(), fields.next().unwrap_or(""), fields.next());
        let seconds: u64 = time[6..8].parse().unwrap_or(0)
            + 60 * time[3..5].parse::<u64>().unwrap_or(0)
            + 3600 * time[0..2].parse::<u64>().unwrap_or(0);
        let bucket = (seconds - (9 * 3600 + 15 * 60)) / 10;
        let entry = reference.entry(bucket).or_default();
        entry.0 += 1;
        entry.1 += u64::from(level == Some("ERROR"));
        entry.2 += u64::from(line.contains("worker-3"));
    }

    let last = *reference.keys().last().expect("events");
    let (frequency, _) = count(
        &[(path.path(), &profile())],
        buckets(((last + 1) * 10) as i64, 10),
        &[query("worker-3", &[])],
        &CancellationToken::new(),
    );
    for (index, bucket) in frequency.buckets().iter().enumerate() {
        let (total, errors, worker) = reference.get(&(index as u64)).copied().unwrap_or_default();
        assert_eq!(bucket.total(), total, "bucket {index}");
        assert_eq!(
            bucket.severities().count(Severity::Error),
            errors,
            "bucket {index}"
        );
        assert_eq!(bucket.query_counts(), &[worker], "bucket {index}");
    }
    assert!(frequency.buckets().len() > 2);
}
