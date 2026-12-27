use log_gen::GeneratorConfig;

use crate::support::{generate_bytes, plain_config};

#[test]
fn reaches_target_and_stops_at_first_record_boundary() {
    let config = GeneratorConfig {
        target_bytes: 10_000,
        ..plain_config()
    };
    let (bytes, summary) = generate_bytes(&config);

    assert!(bytes.len() >= 10_000);
    assert_eq!(summary.bytes, bytes.len() as u64);
    // Removing the last record would fall short of the target.
    let without_last = bytes[..bytes.len() - 1]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    assert!(without_last < 10_000, "overshot by more than one record");
}

#[test]
fn summary_counts_records_and_lines() {
    let (bytes, summary) = generate_bytes(&GeneratorConfig {
        target_bytes: 20_000,
        multiline_per_mille: 300,
        ..plain_config()
    });
    let newlines = bytes.iter().filter(|byte| **byte == b'\n').count() as u64;

    assert_eq!(summary.physical_lines, newlines);
    assert!(summary.records > 0);
    assert!(
        summary.physical_lines > summary.records,
        "stack traces add lines"
    );
}

#[test]
fn long_lines_reach_configured_length() {
    let (text, _) = crate::support::generate_text(&GeneratorConfig {
        long_line_per_mille: 1000,
        long_line_bytes: 70_000,
        target_bytes: 1,
        ..plain_config()
    });
    let first_line = text.lines().next().unwrap_or_default();
    assert!(
        first_line.len() >= 70_000,
        "length was {}",
        first_line.len()
    );
}
