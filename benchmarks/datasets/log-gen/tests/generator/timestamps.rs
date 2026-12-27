use log_gen::GeneratorConfig;

use crate::support::{generate_text, plain_config};

fn timestamps(text: &str) -> Vec<&str> {
    text.lines().map(|line| &line[..23]).collect()
}

#[test]
fn timestamps_advance_by_the_interval() {
    let (text, _) = generate_text(&GeneratorConfig {
        start_unix_ms: 1_767_225_600_000, // 2026-01-01 00:00:00 UTC
        interval_ms: 250,
        ..plain_config()
    });
    let stamps = timestamps(&text);
    assert_eq!(stamps[0], "2026-01-01 00:00:00.000");
    assert_eq!(stamps[1], "2026-01-01 00:00:00.250");
    assert_eq!(stamps[4], "2026-01-01 00:00:01.000");
}

#[test]
fn timestamps_roll_over_midnight_and_year_end() {
    let (text, _) = generate_text(&GeneratorConfig {
        start_unix_ms: 1_798_761_599_000, // 2026-12-31 23:59:59 UTC
        interval_ms: 1_000,
        ..plain_config()
    });
    let stamps = timestamps(&text);
    assert_eq!(stamps[0], "2026-12-31 23:59:59.000");
    assert_eq!(stamps[1], "2027-01-01 00:00:00.000");
}

#[test]
fn timestamps_handle_leap_day() {
    let (text, _) = generate_text(&GeneratorConfig {
        start_unix_ms: 1_835_308_800_000, // 2028-02-28 00:00:00 UTC
        interval_ms: 86_400_000,
        ..plain_config()
    });
    let stamps = timestamps(&text);
    assert_eq!(stamps[1], "2028-02-29 00:00:00.000");
    assert_eq!(stamps[2], "2028-03-01 00:00:00.000");
}

#[test]
fn out_of_order_records_are_earlier_than_their_predecessor_and_counted() {
    let (text, summary) = generate_text(&GeneratorConfig {
        out_of_order_per_mille: 200,
        out_of_order_max_ms: 5_000,
        interval_ms: 100,
        target_bytes: 64 * 1024,
        ..plain_config()
    });
    let stamps = timestamps(&text);
    let backwards = stamps.windows(2).filter(|pair| pair[1] < pair[0]).count() as u64;

    assert!(summary.out_of_order_records > 0);
    assert!(backwards > 0);
    assert!(backwards <= summary.out_of_order_records);
}

#[test]
fn summary_reports_last_in_order_timestamp() {
    let (_, summary) = generate_text(&GeneratorConfig {
        start_unix_ms: 1_000,
        interval_ms: 10,
        ..plain_config()
    });
    assert_eq!(
        summary.last_timestamp_unix_ms,
        1_000 + 10 * (summary.records - 1)
    );
}
