//! Grouping `log-gen` output, whose multiline records and line counts are
//! known, in every encoding and line ending.

use log_gen::{Encoding, GeneratorConfig, LineEnding, write_file};
use logsy_io::decode;
use logsy_model::CancellationToken;
use logsy_parser::GroupingOutcome;

use crate::support::{TempPath, fixture_profile, group_file, must};

fn check(encoding: Encoding, line_ending: LineEnding) {
    let config = GeneratorConfig {
        seed: 21,
        target_bytes: 96 * 1024,
        encoding,
        line_ending,
        multiline_per_mille: 150,
        malformed_per_mille: 0,
        ..GeneratorConfig::default()
    };
    let path = TempPath::new("log-gen");
    let truth = must(write_file(&config, path.path()), "generate");
    let profile = fixture_profile("log-gen-text.toml");

    let grouped = group_file(path.path(), &profile, &CancellationToken::new());

    assert_eq!(
        grouped.outcome,
        GroupingOutcome::Completed {
            records: truth.records,
            lines: truth.physical_lines
        },
        "{encoding:?} {line_ending:?}"
    );
    let unit = if matches!(encoding, Encoding::Utf16Le | Encoding::Utf16Be) {
        2
    } else {
        1
    };
    let mut expected_start = grouped.encoding.content_start.get();
    let mut multiline = 0;
    for record in &grouped.records {
        let span = record.event().span();
        // Records tile the source: each starts right after the previous
        // one's terminator (LF, or CR LF).
        let gap = span.start().get() - expected_start;
        assert!(
            gap == 0 || gap == unit || gap == 2 * unit,
            "gap {gap} at {span:?}"
        );
        let bytes = &grouped.bytes[span.start().get() as usize..span.end().get() as usize];
        let text = decode(grouped.encoding.encoding, bytes, span.start());
        assert!(text.text().starts_with("2026-"), "{:?}", text.text());
        if record.event().lines().count() > 1 {
            multiline += 1;
            assert!(
                text.text().contains("\n   at Logsy.Synthetic."),
                "{:?}",
                text.text()
            );
        }
        assert!(!record.is_headless());
        expected_start = span.end().get() + unit;
    }
    assert!(multiline > 0, "fixture has stack traces");
}

#[test]
fn utf8_lf_records_match_the_generator() {
    check(Encoding::Utf8, LineEnding::Lf);
}

#[test]
fn utf8_mixed_endings_records_match_the_generator() {
    check(Encoding::Utf8Bom, LineEnding::Mixed);
}

#[test]
fn utf16_records_keep_spans_in_original_bytes() {
    check(Encoding::Utf16Le, LineEnding::CrLf);
    check(Encoding::Utf16Be, LineEnding::Lf);
}
