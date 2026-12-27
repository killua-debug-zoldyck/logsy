//! Several sources count into the same buckets; each is reported once.

use logsy_analytics::FrequencyOutcome;
use logsy_model::CancellationToken;
use logsy_parser::Severity;

use crate::support::{TempPath, buckets, count, profile, query};

#[test]
fn sources_count_into_shared_buckets() {
    let first = TempPath::with_bytes(
        "first",
        b"2026-03-01 09:15:01.000 ERROR timeout\n2026-03-01 09:15:11.000 INFO ok\n",
    );
    let second = TempPath::with_bytes(
        "second",
        b"2026-03-01 09:15:02.000 ERROR timeout\n2026-03-01 09:15:03.000 WARN slow\n",
    );
    let profile = profile();
    let (frequency, reports) = count(
        &[(first.path(), &profile), (second.path(), &profile)],
        buckets(20, 10),
        &[query("timeout", &[])],
        &CancellationToken::new(),
    );
    let first_bucket = &frequency.buckets()[0];
    assert_eq!(first_bucket.total(), 3);
    assert_eq!(first_bucket.severities().count(Severity::Error), 2);
    assert_eq!(first_bucket.query_counts(), &[2]);
    assert_eq!(frequency.buckets()[1].total(), 1);
    assert_eq!(reports.len(), 2);
    assert!(matches!(
        reports[0].result,
        Ok(FrequencyOutcome::Counted { events: 2 })
    ));
    assert!(matches!(
        reports[1].result,
        Ok(FrequencyOutcome::Counted { events: 2 })
    ));
}

#[test]
fn a_cancelled_count_reports_every_source_cancelled() {
    let path = TempPath::with_bytes("cancel", b"2026-03-01 09:15:01.000 ERROR x\n");
    let profile = profile();
    let cancel = CancellationToken::new();
    cancel.cancel();
    let (frequency, reports) = count(
        &[(path.path(), &profile), (path.path(), &profile)],
        buckets(10, 10),
        &[],
        &cancel,
    );
    assert_eq!(frequency.buckets()[0].total(), 0);
    assert!(
        reports
            .iter()
            .all(|report| matches!(report.result, Ok(FrequencyOutcome::Cancelled)))
    );
}
