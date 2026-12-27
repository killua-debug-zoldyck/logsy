//! A generated fixture against an independent reading of the same files.

use std::path::Path;

use log_gen::{GeneratorConfig, write_file};
use logsy_parser::TimelineFilter;

use crate::support::{Log, build, must, parse, texts};

/// Every record's time text and whole first line, as a plain split finds
/// them.
fn reference(path: &Path) -> Vec<(String, String)> {
    let text = must(std::fs::read_to_string(path));
    text.lines()
        .filter(|line| line.starts_with("20"))
        .map(|line| (line[..23].to_owned(), line.to_owned()))
        .collect()
}

#[test]
fn a_generated_timeline_is_the_stable_sort_of_its_files() {
    let profile_text = must(std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/profiles/log-gen-text.toml"),
    ));
    let mut logs = Vec::new();
    let mut expected = Vec::new();
    for seed in 1..=3 {
        let config = GeneratorConfig {
            seed,
            target_bytes: 64 * 1024,
            interval_ms: 100,
            out_of_order_per_mille: 100,
            out_of_order_max_ms: 60_000,
            malformed_per_mille: 0,
            multiline_per_mille: 0,
            ..GeneratorConfig::default()
        };
        let path = std::env::temp_dir().join(format!(
            "logsy-parser-timeline-gen-{}-{seed}.log",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        must(write_file(&config, &path));
        expected.extend(reference(&path));
        let bytes = must(std::fs::read(&path));
        let _ = std::fs::remove_file(&path);
        logs.push(Log::with_profile(seed, &bytes, parse(&profile_text)));
    }
    // Stable: equal times keep the order of sources and lines.
    expected.sort_by(|a, b| a.0.cmp(&b.0));

    let logs: Vec<_> = logs.iter().collect();
    let timeline = build(&logs, &TimelineFilter::default());

    assert!(timeline.counts().out_of_order > 0, "the fixture has some");
    let expected: Vec<_> = expected.into_iter().map(|(_, line)| line).collect();
    assert!(expected.len() > 500);
    let found = texts(&logs, &timeline);
    let first = found.iter().zip(&expected).position(|(a, b)| a != b);
    assert_eq!((found.len(), first), (expected.len(), None));
}
