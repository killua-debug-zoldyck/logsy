//! Several sources: each read with its own profile, each reported once, a
//! failing source does not stop the others.

use logsy_analytics::{MetricError, MetricSourceError, MetricSourceOutcome};
use logsy_model::{CancellationToken, SourceId};

use crate::support::{Source, TempPath, extract, field_metric, profile, timed_profile};

fn other_format() -> logsy_parser::ParserProfile {
    profile(
        "schema_version = 1\nname = \"other\"\n\
         [timestamp]\npattern = '^(?<timestamp>\\d+)'\nformat = \"%s\"\n\
         [[fields]]\nname = \"processing_time\"\npattern = 'took (?<processing_time>\\d+)'\ntype = \"integer\"\nunit = \"ms\"\n",
    )
}

#[test]
fn each_source_is_read_with_its_own_profile() {
    let first = TempPath::with_bytes(
        "first",
        b"2026-03-01 09:15:00.000 INFO ProcessingTime=12ms\n",
    );
    let second = TempPath::with_bytes("second", b"1772356501 took 34\n1772356502 took 56\n");
    let (timed, other) = (timed_profile(), other_format());
    let (samples, reports) = extract(
        &[
            Source::new(first.path(), &timed),
            Source::new(second.path(), &other),
        ],
        &field_metric("processing_time"),
        &CancellationToken::new(),
        None,
    );
    let summary: Vec<_> = samples
        .iter()
        .map(|sample| {
            (
                sample.event.provenance().source(),
                sample.timestamp.instant().unix_seconds(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (SourceId::from_raw(1), 1_772_356_500),
            (SourceId::from_raw(2), 1_772_356_501),
            (SourceId::from_raw(2), 1_772_356_502),
        ]
    );
    assert_eq!(reports.len(), 2);
    assert!(
        reports
            .iter()
            .all(|report| matches!(report.result, Ok(MetricSourceOutcome::Extracted(_))))
    );
}

#[test]
fn a_source_whose_profile_lacks_the_field_fails_alone() {
    let first = TempPath::with_bytes("lacks", b"2026-03-01 09:15:00.000 INFO x\n");
    let second = TempPath::with_bytes("has", b"2026-03-01 09:15:00.000 INFO ProcessingTime=12ms\n");
    let bare = profile("schema_version = 1\nname = \"bare\"\n");
    let timed = timed_profile();
    let (samples, reports) = extract(
        &[
            Source::new(first.path(), &bare),
            Source::new(second.path(), &timed),
        ],
        &field_metric("processing_time"),
        &CancellationToken::new(),
        None,
    );
    assert_eq!(samples.len(), 1);
    assert_eq!(reports[0].source, SourceId::from_raw(1));
    assert!(
        matches!(
            &reports[0].result,
            Err(MetricSourceError::Metric(MetricError::UnknownField { name })) if name == "processing_time"
        ),
        "{:?}",
        reports[0].result
    );
    assert!(matches!(
        reports[1].result,
        Ok(MetricSourceOutcome::Extracted(_))
    ));
}

#[test]
fn a_cancelled_extraction_reports_every_source_cancelled() {
    let path = TempPath::with_bytes(
        "cancel",
        b"2026-03-01 09:15:00.000 INFO ProcessingTime=12ms\n",
    );
    let timed = timed_profile();
    let cancel = CancellationToken::new();
    cancel.cancel();
    let (samples, reports) = extract(
        &[
            Source::new(path.path(), &timed),
            Source::new(path.path(), &timed),
        ],
        &field_metric("processing_time"),
        &cancel,
        None,
    );
    assert!(samples.is_empty());
    assert!(
        reports
            .iter()
            .all(|report| matches!(report.result, Ok(MetricSourceOutcome::Cancelled)))
    );
}

#[test]
fn stopping_ends_the_extraction_and_reports_the_rest_stopped() {
    let path = TempPath::with_bytes(
        "stop",
        b"2026-03-01 09:15:00.000 INFO ProcessingTime=1ms\n2026-03-01 09:15:01.000 INFO ProcessingTime=2ms\n",
    );
    let timed = timed_profile();
    let (samples, reports) = extract(
        &[
            Source::new(path.path(), &timed),
            Source::new(path.path(), &timed),
        ],
        &field_metric("processing_time"),
        &CancellationToken::new(),
        Some(1),
    );
    assert_eq!(samples.len(), 1);
    assert!(
        reports
            .iter()
            .all(|report| matches!(report.result, Ok(MetricSourceOutcome::Stopped)))
    );
}
