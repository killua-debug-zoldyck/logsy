//! What the list of a chart's records says in words: what it lists, how far
//! finding is, why nothing is listed, and which sources changed since.

use super::chart::{period, safe};
use crate::{ChartRecords, Freshness, RecordsStage};

/// The lines above the records.
pub(super) fn notes(records: &ChartRecords) -> Vec<String> {
    let time = records.time();
    let of = format!(
        "{} from {}",
        safe(records.of()),
        period(time.start(), time.end())
    );
    let mut lines = vec![match records.stage() {
        RecordsStage::Finding => format!("Looking for the records of {of}…"),
        RecordsStage::Found => match records.total() {
            0 => format!("No records: the chart counts none for {of}."),
            1 => format!("1 record of {of}."),
            total => format!("{total} records of {of}."),
        },
        RecordsStage::Changed(changed) => {
            let changed = changed.iter().map(|one| {
                format!(
                    "{} changed since the chart was made: {}",
                    safe(&one.label),
                    one.reason
                )
            });
            let changed: Vec<_> = changed.collect();
            format!(
                "No records are listed for {of}. {}. Make the chart again.",
                changed.join("; ")
            )
        }
        RecordsStage::CountDiffers { expected, found } => format!(
            "No records are listed for {of}: {found} were found where the chart counts \
             {expected}. Make the chart again."
        ),
        RecordsStage::Cancelled => format!("Looking for the records of {of} was cancelled."),
        RecordsStage::Failed(why) => {
            format!("The records of {of} could not be found: {}", safe(why))
        }
    }];
    lines.extend(records.notice().map(|notice| format!("Shown: {notice}.")));
    if records.stage() == &RecordsStage::Found {
        lines.extend(stale(records));
    }
    lines
}

/// A line for each source of the records that is not what it was.
fn stale(records: &ChartRecords) -> Vec<String> {
    let mut sources: Vec<_> = records
        .records()
        .iter()
        .map(|record| record.provenance().source())
        .collect();
    sources.dedup();
    sources
        .into_iter()
        .filter_map(|source| {
            let label = safe(records.source_label(source));
            match records.freshness(source) {
                Freshness::Unchanged | Freshness::Grown => None,
                Freshness::Replaced => Some(format!(
                    "{label} was rotated, truncated or replaced since: its records are not gone to."
                )),
                Freshness::Closed => {
                    Some(format!("{label} was closed: its records are not gone to."))
                }
            }
        })
        .collect()
}

/// The text of record `index` for its row and for screen readers: its
/// source, then the start of its first line or why it cannot be read.
pub(super) fn row(records: &ChartRecords, index: usize) -> (String, String) {
    let source = records.records().get(index).map(|record| {
        let label = records.source_label(record.provenance().source());
        safe(label)
    });
    let text = match records.text(index) {
        Some(Ok(line)) => line.text.clone(),
        Some(Err(why)) => format!("cannot be read: {why}"),
        None => "…".to_owned(),
    };
    (source.unwrap_or_default(), text)
}

#[cfg(test)]
mod tests {
    use logsy_analytics::Contributors;
    use logsy_model::{
        ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance, SourceId,
    };
    use logsy_parser::{TimeRange, UtcTimestamp};

    use super::*;
    use crate::{FailedSource, ReadingChoice, SourceRead};

    fn some<T>(value: Option<T>) -> T {
        value.unwrap_or_else(|| panic!("there is none"))
    }

    fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
        result.unwrap_or_else(|error| panic!("{error}"))
    }

    const A: SourceId = SourceId::from_raw(1);

    fn records(stage: RecordsStage, total: u64, shown: u64) -> ChartRecords {
        let start = some(UtcTimestamp::from_unix(1_772_355_600, 0));
        let end = some(UtcTimestamp::from_unix(1_772_355_610, 0));
        let read = vec![SourceRead {
            source: A,
            label: "a.log".to_owned(),
            generation: FileGeneration::from_raw(0),
            len: 100,
            reading: ReadingChoice::default(),
            lacks: None,
        }];
        let time = must(TimeRange::new(start, end));
        let mut records = ChartRecords::finding("took\u{202e}".to_owned(), time, total, read);
        records.stage = stage;
        let span = must(ByteSpan::new(ByteOffset::new(0), ByteOffset::new(5)));
        let provenance = Provenance::new(A, FileGeneration::from_raw(0), span);
        let record = EventRef::new(provenance, must(LineRange::new(1, 1)));
        records.found = Contributors {
            records: (0..shown).map(|_| record).collect(),
            total,
        };
        records
    }

    fn first(records: &ChartRecords) -> String {
        notes(records).remove(0)
    }

    #[test]
    fn each_stage_says_what_it_is_and_names_are_made_safe() {
        let of = "tookU+202E from 2026-03-01 09:00:00 to 09:00:10 UTC";
        let found = records(RecordsStage::Found, 2, 2);
        assert_eq!(first(&found), format!("2 records of {of}."));
        let one = records(RecordsStage::Found, 1, 1);
        assert_eq!(first(&one), format!("1 record of {of}."));
        let none = records(RecordsStage::Found, 0, 0);
        assert_eq!(
            first(&none),
            format!("No records: the chart counts none for {of}.")
        );
        let finding = records(RecordsStage::Finding, 0, 0);
        assert_eq!(first(&finding), format!("Looking for the records of {of}…"));
        let changed = records(
            RecordsStage::Changed(vec![FailedSource {
                source: A,
                label: "a.log".to_owned(),
                reason: "its content is different".to_owned(),
            }]),
            0,
            0,
        );
        assert_eq!(
            first(&changed),
            format!(
                "No records are listed for {of}. a.log changed since the chart was made: its \
                 content is different. Make the chart again."
            )
        );
        let differs = records(
            RecordsStage::CountDiffers {
                expected: 3,
                found: 2,
            },
            0,
            0,
        );
        assert_eq!(
            first(&differs),
            format!(
                "No records are listed for {of}: 2 were found where the chart counts 3. Make \
                 the chart again."
            )
        );
        let cancelled = records(RecordsStage::Cancelled, 0, 0);
        assert_eq!(
            first(&cancelled),
            format!("Looking for the records of {of} was cancelled.")
        );
        let failed = records(RecordsStage::Failed("no disk".to_owned()), 0, 0);
        assert_eq!(
            first(&failed),
            format!("The records of {of} could not be found: no disk")
        );
    }

    #[test]
    fn a_cut_list_and_a_changed_source_are_said() {
        let mut cut = records(RecordsStage::Found, 12_000, 3);
        assert_eq!(
            notes(&cut)[1],
            "Shown: showing the first 3 of 12,000 records — select a smaller part of the chart."
        );
        cut.freshness.insert(A, Freshness::Replaced);
        assert_eq!(
            notes(&cut)[2],
            "a.log was rotated, truncated or replaced since: its records are not gone to."
        );
        cut.freshness.insert(A, Freshness::Closed);
        assert_eq!(
            notes(&cut)[2],
            "a.log was closed: its records are not gone to."
        );
        cut.freshness.insert(A, Freshness::Grown);
        assert_eq!(notes(&cut).len(), 2, "growing changes nothing");
    }

    #[test]
    fn a_row_names_its_source_and_its_text() {
        let mut found = records(RecordsStage::Found, 2, 2);
        assert_eq!(row(&found, 0), ("a.log".to_owned(), "…".to_owned()));
        found.texts.take(vec![(0, Err("gone".to_owned()))]);
        assert_eq!(row(&found, 0).1, "cannot be read: gone");
        assert_eq!(row(&found, 9), (String::new(), "…".to_owned()));
    }
}
