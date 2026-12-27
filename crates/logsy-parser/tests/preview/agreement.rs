//! The preview says what the real run does, because it runs the same code.

use std::ops::ControlFlow;

use logsy_model::CancellationToken;
use logsy_parser::{
    FieldSource, FieldValue, ParserProfile, Previewed, ProfileLimits, SearchConfig, TimedSource,
    TimelineConfig, TimelineFilter, TimelineInput, TimelineOutcome, build_timeline, search_field,
};
use logsy_search::{Matcher, Query, RegexLimits, RegexPattern};

use crate::support::{GENERATION, Log, PROFILE, must};

fn awkward() -> Vec<Vec<u8>> {
    let text = "head\r\n100 INFO took=1 user=a\r\n  at b took=2\r\nx9 LOUD took=z\r\n\
                102 took=99999999999999999999 user=é\r\n\r\n103 WARN user=\r\n104 ERROR took=-5";
    let mut utf16 = b"\xFF\xFE".to_vec();
    utf16.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    vec![
        text.as_bytes().to_vec(),
        utf16,
        b"100 INFO user=\xFF\xFE took=3\n\xC3(\n".to_vec(),
    ]
}

#[test]
fn the_preview_agrees_with_the_timeline_and_field_search() {
    let profile = must(ParserProfile::parse(PROFILE, &ProfileLimits::default()));
    let never = CancellationToken::new();
    let anything = RegexPattern {
        pattern: ".*".to_owned(),
        ..RegexPattern::default()
    };
    let anything = Query::from(must(Matcher::regex(&anything, &RegexLimits::default())));
    for bytes in awkward() {
        let log = Log::new(&bytes);
        let preview = log.preview_with(PROFILE);
        assert!(preview.complete && !preview.records.is_empty());
        let source = FieldSource {
            reader: &log.reader,
            encoding: log.encoding,
            profile: &profile,
            source: log.input().source,
            generation: GENERATION,
        };

        let input = TimelineInput {
            source: TimedSource {
                source,
                zone: None,
                reference_year: None,
            },
            label: "x",
        };
        let built = build_timeline(
            &[input],
            &TimelineFilter::default(),
            &TimelineConfig::default(),
            &never,
            |_| {},
        );
        let TimelineOutcome::Built(timeline) = must(built) else {
            panic!("nothing cancelled it");
        };
        let mut real: Vec<_> = timeline
            .window(0..timeline.len())
            .iter()
            .map(|entry| (entry.event(), entry.timestamp(), entry.severity()))
            .collect();
        real.sort_by_key(|(event, ..)| *event);
        let previewed: Vec<_> = preview
            .records
            .iter()
            .map(|one| {
                let time = one.timestamp.value().map(|time| time.instant());
                (one.event, time, one.severity.value().copied())
            })
            .collect();
        assert_eq!(previewed, real);
        let counts = timeline.counts().untimed;
        let totals = preview.totals.timestamps;
        assert_eq!(
            (counts.missing, counts.invalid, counts.unplaced),
            (totals.missing, totals.invalid, totals.unplaced)
        );

        for (index, field) in profile.fields().iter().enumerate() {
            let mut hits = Vec::new();
            search_field(
                &[source],
                field.name(),
                &anything,
                &SearchConfig::default(),
                &never,
                |hit| {
                    hits.push((hit.event, hit.value, hit.value_span));
                    ControlFlow::Continue(())
                },
            );
            let previewed: Vec<(_, FieldValue, _)> = preview
                .records
                .iter()
                .filter_map(|one| match &one.fields[index] {
                    Previewed::Value { value, span } => {
                        Some((one.event, value.value.clone(), *span))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(previewed, hits, "{}", field.name());
        }
    }
}
