use logsy_parser::{SourceReadOutcome, TimelineFilter, build_timeline};

use logsy_model::CancellationToken;

use crate::support::{Log, build, parse, rows, texts};

#[test]
fn sources_of_different_formats_and_encodings_share_one_timeline() {
    let a = Log::new(1, "1772356500 INFO a\n");
    let profile = parse(
        "schema_version = 1\nname = \"iso\"\n\
         [timestamp]\npattern = '^\\[(?<timestamp>[^\\]]+)\\]'\nformat = \"%Y-%m-%d %H:%M:%S\"\n\
         timezone = \"+01:00\"\n[severity]\npattern = '\\] (?<severity>\\w+)'\n",
    );
    let mut bytes = b"\xFF\xFE".to_vec();
    let text = "[2026-03-01 10:15:01] error é\r\n";
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let b = Log::with_profile(2, &bytes, profile);
    let logs = [&b, &a];
    let timeline = build(&logs, &TimelineFilter::default());
    assert_eq!(
        texts(&logs, &timeline),
        ["1772356500 INFO a", "[2026-03-01 10:15:01] error é"]
    );
    assert_eq!(rows(&timeline)[1].1, Some(1_772_356_501));
}

#[test]
fn a_source_that_fails_is_reported_and_the_others_are_shown() {
    let text: String = (0..20_000).map(|n| format!("{n} INFO x\n")).collect();
    let broken = Log::new(1, &text);
    let good = Log::new(2, "50000 INFO good\n");
    let inputs = [broken.input(), good.input()];
    // It is cut short while it is read.
    let mut cut = false;
    let outcome = build_timeline(
        &inputs,
        &TimelineFilter::default(),
        &logsy_parser::TimelineConfig::default(),
        &CancellationToken::new(),
        |_| {
            if !cut {
                broken.rewrite("100 INFO x\n");
                cut = true;
            }
        },
    );
    let Ok(logsy_parser::TimelineOutcome::Built(timeline)) = outcome else {
        panic!("{outcome:?}");
    };
    let [first, second] = timeline.reports() else {
        panic!("{:?}", timeline.reports());
    };
    assert_eq!(first.source, broken.id);
    assert!(first.result.is_err(), "{first:?}");
    assert!(matches!(
        second.result,
        Ok(SourceReadOutcome::Read { events: 1 })
    ));
    let last = timeline.entry(timeline.len() - 1);
    assert_eq!(last.map(|entry| timeline.label(entry)), Some("log-2"));
    // What was read before the failure stays, and is counted.
    assert!(timeline.counts().events > 1);
}
