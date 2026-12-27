//! Searching one named field across sources with different formats.

use logsy_model::CancellationToken;
use logsy_parser::{FieldSearchCounts, FieldSourceOutcome, FieldValue};
use logsy_search::{CaseSensitivity, Matcher, Query, RegexLimits, RegexPattern};

use crate::support::{TempPath, literal, must, profile, search};

fn text_profile() -> logsy_parser::ParserProfile {
    profile(
        "schema_version = 1\nname = \"text\"\n[timestamp]\npattern = '^(?<timestamp>\\S+)'\nformat = '%s'\n\
         [[fields]]\nname = \"request_id\"\npattern = 'req=(?<request_id>\\w+)'\n\
         [multiline]\nstrategy = \"timestamp_boundary\"\n",
    )
}

fn json_profile() -> logsy_parser::ParserProfile {
    profile(
        "schema_version = 1\nname = \"json\"\n[[fields]]\nname = \"request_id\"\npattern = '\"rid\":\"(?<request_id>\\w+)\"'\n",
    )
}

#[test]
fn a_named_field_is_found_in_every_source_that_defines_it() {
    let text = TempPath::with_bytes(
        "text",
        b"1797501600 start req=abc123\n   detail line\n1797501601 other req=zzz\n1797501602 no id\n",
    );
    let json = TempPath::with_bytes(
        "json",
        b"{\"rid\":\"abc123\",\"msg\":\"x\"}\n{\"msg\":\"none\"}\n",
    );
    let plain = TempPath::with_bytes("plain", b"abc123 everywhere\n");
    let (text_profile, json_profile) = (text_profile(), json_profile());
    let no_fields = profile("schema_version = 1\nname = \"plain\"\n");

    let (hits, reports) = search(
        &[
            (text.path(), &text_profile),
            (json.path(), &json_profile),
            (plain.path(), &no_fields),
        ],
        "request_id",
        &literal("abc123"),
        &CancellationToken::new(),
    );

    let found: Vec<_> = hits
        .iter()
        .map(|hit| {
            (
                hit.event.provenance().source().get(),
                hit.event.lines().first(),
                hit.event.lines().count(),
                hit.value.clone(),
                (hit.value_span.start().get(), hit.value_span.end().get()),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (1, 1, 2, FieldValue::Text("abc123".to_owned()), (21, 27)),
            (2, 1, 1, FieldValue::Text("abc123".to_owned()), (8, 14)),
        ]
    );
    let outcomes: Vec<_> = reports
        .into_iter()
        .map(|report| (report.source.get(), must(report.result, "source search")))
        .collect();
    assert_eq!(
        outcomes,
        [
            (
                1,
                FieldSourceOutcome::Searched(FieldSearchCounts {
                    records: 3,
                    matched: 1,
                    missing: 1,
                    invalid: 0,
                    truncated: 0,
                })
            ),
            (
                2,
                FieldSourceOutcome::Searched(FieldSearchCounts {
                    records: 2,
                    matched: 1,
                    missing: 1,
                    invalid: 0,
                    truncated: 0,
                })
            ),
            (3, FieldSourceOutcome::FieldNotDefined),
        ]
    );
}

#[test]
fn a_regex_query_matches_field_values_not_whole_lines() {
    let source = TempPath::with_bytes("regex", b"1 req=ab1\n2 req=xab\n3 note=ab9\n");
    let query = Query::from(must(
        Matcher::regex(
            &RegexPattern {
                pattern: "^ab".to_owned(),
                case: CaseSensitivity::Sensitive,
            },
            &RegexLimits::default(),
        ),
        "regex",
    ));
    let profile = text_profile();

    let (hits, _) = search(
        &[(source.path(), &profile)],
        "request_id",
        &query,
        &CancellationToken::new(),
    );

    let values: Vec<_> = hits.into_iter().map(|hit| hit.value).collect();
    assert_eq!(values, [FieldValue::Text("ab1".to_owned())]);
}

#[test]
fn value_spans_point_at_original_bytes_in_utf16_sources() {
    let text = "1797501600 x req=abc123\n";
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let source = TempPath::with_bytes("utf16", &bytes);
    let profile = text_profile();

    let (hits, _) = search(
        &[(source.path(), &profile)],
        "request_id",
        &literal("abc123"),
        &CancellationToken::new(),
    );

    let span = hits[0].value_span;
    let start = 2 + 2 * text.find("abc123").expect("id") as u64;
    assert_eq!((span.start().get(), span.end().get()), (start, start + 12));
}

#[test]
fn a_cancelled_search_reports_each_source_as_cancelled() {
    let good = TempPath::with_bytes("good", b"1 req=abc123\n");
    let profile = text_profile();
    let cancelled = CancellationToken::new();
    cancelled.cancel();

    let (hits, reports) = search(
        &[(good.path(), &profile)],
        "request_id",
        &literal("abc123"),
        &cancelled,
    );

    assert!(hits.is_empty());
    assert_eq!(
        reports
            .into_iter()
            .map(|report| must(report.result, "result"))
            .collect::<Vec<_>>(),
        [FieldSourceOutcome::Cancelled]
    );
}

#[test]
fn an_event_longer_than_the_read_limit_is_searched_in_its_first_bytes_and_counted() {
    use std::ops::ControlFlow;

    use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
    use logsy_model::{FileGeneration, SourceId};
    use logsy_parser::{FieldSource, search_field};
    use logsy_search::SearchConfig;

    let tail = "   detail\n".repeat(60);
    let bytes = format!("1 req=early\n{tail}2 late\n{tail}   req=hidden\n");
    let source = TempPath::with_bytes("long", bytes.as_bytes());
    let reader = must(
        PositionedReader::open(source.path(), must(ReadLimits::new(256), "limits")),
        "open",
    );
    let profile = text_profile();
    let input = FieldSource {
        reader: &reader,
        encoding: must(
            detect_source_encoding(&reader, EncodingChoice::Detect),
            "encoding",
        ),
        profile: &profile,
        source: SourceId::from_raw(1),
        generation: FileGeneration::FIRST,
    };
    let config = must(SearchConfig::new(256, 4096), "config");
    let mut values = Vec::new();

    let reports = search_field(
        &[input],
        "request_id",
        &crate::support::literal("e"),
        &config,
        &CancellationToken::new(),
        |hit| {
            values.push(hit.value);
            ControlFlow::Continue(())
        },
    );

    assert_eq!(values, [FieldValue::Text("early".to_owned())]);
    assert_eq!(
        reports
            .into_iter()
            .map(|report| must(report.result, "result"))
            .collect::<Vec<_>>(),
        [FieldSourceOutcome::Searched(FieldSearchCounts {
            records: 2,
            matched: 1,
            missing: 1,
            invalid: 0,
            truncated: 2,
        })]
    );
}
