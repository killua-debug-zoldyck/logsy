use std::time::Duration;

use logsy_app::SessionConfig;
use logsy_io::{PollConfig, ReadLimits};

use crate::support::{Files, append, must};

#[test]
fn a_large_file_that_is_indexed_does_not_starve_the_others() {
    let (min, max) = (Duration::from_millis(10), Duration::from_millis(20));
    // One read of 64 bytes in a round: the large file needs 16,000 rounds.
    let config = must(PollConfig::new(min, max, 1));
    let reads = SessionConfig {
        reads: must(ReadLimits::new(64)),
        ..SessionConfig::default()
    };
    let mut files = Files::reading(config, reads);
    let large = files.follow("large.log", &"0123456789abcde\n".repeat(64_000));
    let small = files.follow("small.log", "one\n");
    files.wait_for_lines(small, 1);
    for lines in 2..=5 {
        append(&files.path("small.log"), "more\n");
        files.wait_for_lines(small, lines);
    }
    assert!(files.now(large).indexed_bytes > 0);
    assert!(
        files.now(large).indexed_bytes < files.now(large).source_len,
        "the large file was done too early for this test to say anything"
    );
}

#[test]
fn a_large_file_is_read_without_pauses() {
    let slow = Duration::from_secs(5);
    let config = must(PollConfig::new(slow, slow, 1));
    let mut files = Files::new(config);
    // Forty reads of 1 MiB: with a pause after each it would take minutes.
    let large = files.follow("large.log", &"0123456789abcde\n".repeat(40 * 65_536));
    files.wait_for_lines(large, 40 * 65_536);
}
