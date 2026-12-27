//! Top occurrences of a field's values across sources, with exact totals
//! and the first occurrence of each value.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_analytics::{DistributionLimits, TopValues, TopValuesOutcome, top_values};
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{FieldSource, ParserProfile, ProfileLimits, SearchConfig};

use crate::support::must;

struct TempPath(PathBuf);

impl TempPath {
    fn with_bytes(name: &str, bytes: &[u8]) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-analytics-top-{}-{name}-{unique}.log",
            std::process::id()
        ));
        must(std::fs::write(&path, bytes), "write source");
        Self(path)
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn profile() -> ParserProfile {
    must(
        ParserProfile::parse(
            "schema_version = 1\nname = \"t\"\n\
             [[fields]]\nname = \"code\"\npattern = 'code=(?<code>\\S+)'\n\
             [[fields]]\nname = \"status\"\npattern = 'status=(?<status>\\S+)'\ntype = \"integer\"\n",
            &ProfileLimits::default(),
        ),
        "profile",
    )
}

fn run(
    paths: &[&Path],
    field: &str,
    count: usize,
    limits: &DistributionLimits,
) -> (TopValues, Vec<logsy_analytics::TopValuesSourceReport>) {
    let profile = profile();
    let readers: Vec<_> = paths
        .iter()
        .map(|path| must(PositionedReader::open(path, ReadLimits::default()), "open"))
        .collect();
    let inputs: Vec<_> = readers
        .iter()
        .zip(1..)
        .map(|(reader, id)| FieldSource {
            reader,
            encoding: must(
                detect_source_encoding(reader, EncodingChoice::Detect),
                "encoding",
            ),
            profile: &profile,
            source: SourceId::from_raw(id),
            generation: FileGeneration::FIRST,
        })
        .collect();
    top_values(
        &inputs,
        field,
        count,
        limits,
        &SearchConfig::default(),
        &CancellationToken::new(),
    )
}

#[test]
fn the_most_frequent_values_come_first_with_exact_counts() {
    let text = "code=E1\ncode=E2\nno code here\ncode=E1\ncode=E3\ncode=E2\ncode=E1\n";
    let path = TempPath::with_bytes("rank", text.as_bytes());
    let (top, reports) = run(&[&path.0], "code", 2, &DistributionLimits::default());
    let entries: Vec<_> = top
        .entries()
        .iter()
        .map(|entry| (entry.value.as_str(), entry.count))
        .collect();
    assert_eq!(entries, vec![("E1", 3), ("E2", 2)]);
    assert_eq!(top.with_value(), 6);
    assert_eq!(top.missing(), 1);
    assert_eq!(top.distinct(), 3);
    assert_eq!(top.not_shown(), 1);
    assert!(!top.distinct_limit_reached());
    assert!(matches!(
        reports[0].result,
        Ok(TopValuesOutcome::Counted { events: 7 })
    ));
}

#[test]
fn ties_rank_by_first_occurrence_and_link_to_it() {
    let text = "code=B\ncode=A\ncode=A\ncode=B\n";
    let path = TempPath::with_bytes("ties", text.as_bytes());
    let (top, _) = run(&[&path.0], "code", 10, &DistributionLimits::default());
    let first = &top.entries()[0];
    assert_eq!((first.value.as_str(), first.count), ("B", 2));
    assert_eq!(first.first.span().start().get(), 0);
    let second = &top.entries()[1];
    assert_eq!(second.value, "A");
    let bytes = must(std::fs::read(&path.0), "read");
    let span = second.first_value_span;
    assert_eq!(
        &bytes[span.start().get() as usize..span.end().get() as usize],
        b"A"
    );
    assert_eq!(second.first.lines().first(), 2);
}

#[test]
fn values_from_several_sources_are_counted_together() {
    let first = TempPath::with_bytes("first", b"code=X\ncode=Y\n");
    let second = TempPath::with_bytes("second", b"code=Y\ncode=Y\n");
    let (top, reports) = run(
        &[&first.0, &second.0],
        "code",
        5,
        &DistributionLimits::default(),
    );
    let entries: Vec<_> = top
        .entries()
        .iter()
        .map(|entry| {
            (
                entry.value.as_str(),
                entry.count,
                entry.first.provenance().source(),
            )
        })
        .collect();
    assert_eq!(
        entries,
        vec![
            ("Y", 3, SourceId::from_raw(1)),
            ("X", 1, SourceId::from_raw(1))
        ]
    );
    assert_eq!(reports.len(), 2);
}

#[test]
fn numeric_fields_count_by_their_value_and_invalid_ones_apart() {
    let text = "status=200\nstatus=500\nstatus=200\nstatus=oops\n";
    let path = TempPath::with_bytes("numeric", text.as_bytes());
    let (top, _) = run(&[&path.0], "status", 5, &DistributionLimits::default());
    let entries: Vec<_> = top
        .entries()
        .iter()
        .map(|entry| (entry.value.as_str(), entry.count))
        .collect();
    assert_eq!(entries, vec![("200", 2), ("500", 1)]);
    assert_eq!(top.invalid(), 1);
    assert_eq!(top.with_value(), 3);
}

#[test]
fn beyond_the_distinct_limit_values_are_counted_as_untracked() {
    let text = "code=A\ncode=B\ncode=C\ncode=A\ncode=D\ncode=B\n";
    let path = TempPath::with_bytes("limit", text.as_bytes());
    let limits = must(DistributionLimits::new(10, 10, 2, 64), "limits");
    let (top, _) = run(&[&path.0], "code", 5, &limits);
    let entries: Vec<_> = top
        .entries()
        .iter()
        .map(|entry| (entry.value.as_str(), entry.count))
        .collect();
    // A and B are tracked; C and D arrive after the limit.
    assert_eq!(entries, vec![("A", 2), ("B", 2)]);
    assert!(top.distinct_limit_reached());
    assert_eq!(top.untracked(), 2);
    assert_eq!(top.with_value(), 6);
    let tracked: u64 = top.entries().iter().map(|entry| entry.count).sum();
    assert_eq!(
        tracked + top.not_shown() + top.untracked(),
        top.with_value()
    );
}

#[test]
fn values_longer_than_the_limit_are_counted_not_kept() {
    let long = "x".repeat(100);
    let text = format!("code={long}\ncode=short\n");
    let path = TempPath::with_bytes("long", text.as_bytes());
    let limits = must(DistributionLimits::new(10, 10, 10, 64), "limits");
    let (top, _) = run(&[&path.0], "code", 5, &limits);
    assert_eq!(top.entries().len(), 1);
    assert_eq!(top.too_long(), 1);
    assert_eq!(top.with_value(), 2);
    let tracked: u64 = top.entries().iter().map(|entry| entry.count).sum();
    assert_eq!(
        tracked + top.not_shown() + top.untracked() + top.too_long(),
        top.with_value()
    );
}

#[test]
fn a_source_without_the_field_is_reported_alone() {
    let path = TempPath::with_bytes("unknown", b"code=A\n");
    let (top, reports) = run(&[&path.0], "nope", 5, &DistributionLimits::default());
    assert!(top.entries().is_empty());
    assert!(matches!(
        reports[0].result,
        Ok(TopValuesOutcome::FieldNotDefined)
    ));
}

#[test]
fn many_tied_values_keep_their_first_occurrence_order() {
    let names: Vec<String> = (0..20).map(|index| format!("V{index:02}")).collect();
    let mut text = String::new();
    for name in names.iter().rev() {
        text.push_str(&format!("code={name}\n"));
    }
    let path = TempPath::with_bytes("many-ties", text.as_bytes());
    let (top, _) = run(&[&path.0], "code", 20, &DistributionLimits::default());
    let order: Vec<_> = top
        .entries()
        .iter()
        .map(|entry| entry.value.clone())
        .collect();
    let expected: Vec<_> = names.iter().rev().cloned().collect();
    assert_eq!(order, expected);
}
