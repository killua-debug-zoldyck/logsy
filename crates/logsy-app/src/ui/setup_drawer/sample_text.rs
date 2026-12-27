//! The words and marks of the live sample: where the time, the level and
//! each field are in the first line of a record, how many lines were joined
//! to it, and the counts under it.

use std::ops::Range;

use logsy_model::ByteSpan;
use logsy_parser::{PreviewTotals, Previewed};

use crate::ui::number_text::grouped;
use crate::{DisplayText, PreviewReport};

/// Columns of the first line of a record that are shown.
const COLUMNS: usize = 400;

/// One record of the sample as it is drawn.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct SampleRow {
    /// The number of its first line.
    pub(super) line: u64,
    /// The start of its first line as drawn.
    pub(super) text: String,
    /// Where its time is in `text`, if it was read there.
    pub(super) time: Option<Range<usize>>,
    /// Where its level is in `text`, if it was read there.
    pub(super) level: Option<Range<usize>>,
    /// Where each field that was read there is in `text`, with the field's
    /// name.
    pub(super) fields: Vec<(String, Range<usize>)>,
    /// The lines joined to it, after the first.
    pub(super) joined: u64,
}

/// The row of record `index` of `report`. Where its time and level are is
/// known only for a file in UTF-8, whose bytes are its text.
pub(super) fn sample_row(report: &PreviewReport, index: usize, is_utf8: bool) -> SampleRow {
    let Some(record) = report.preview.records.get(index) else {
        return SampleRow::default();
    };
    let lines = record.event.lines();
    let line = lines.first();
    let joined = lines.count().saturating_sub(1);
    let text = match report.lines.get(index) {
        Some(Ok(start)) => start.text.as_str(),
        Some(Err(_)) | None => "",
    };
    let drawn = DisplayText::new(text, 0, COLUMNS);
    let start = record.event.span().start().get();
    let place = |span: Option<ByteSpan>| {
        let span = span.filter(|_| is_utf8)?;
        let range = in_line(text, start, span)?;
        Some(drawn.drawn_at(range.start)..drawn.drawn_at(range.end))
    };
    let names = report.preview.totals.fields.iter().map(|field| &field.name);
    let fields = names
        .zip(&record.fields)
        .filter_map(|(name, field)| Some((name.clone(), place(span_of(field))?)))
        .collect();
    SampleRow {
        line,
        text: drawn.text().to_owned(),
        time: place(span_of(&record.timestamp)),
        level: place(span_of(&record.severity)),
        fields,
        joined,
    }
}

fn span_of<T, E>(previewed: &Previewed<T, E>) -> Option<ByteSpan> {
    match previewed {
        Previewed::Value { span, .. } | Previewed::Invalid { span, .. } => Some(*span),
        Previewed::Missing | Previewed::NotDefined => None,
    }
}

/// Where `span` of the file is in `text`, a line that starts at byte
/// `start`; `None` if it is not all in it or cuts a character.
fn in_line(text: &str, start: u64, span: ByteSpan) -> Option<Range<usize>> {
    let from = usize::try_from(span.start().get().checked_sub(start)?).ok()?;
    let to = usize::try_from(span.end().get().checked_sub(start)?).ok()?;
    let fits = to <= text.len() && text.is_char_boundary(from) && text.is_char_boundary(to);
    (from < to && fits).then_some(from..to)
}

/// "100 records · 100 on the timeline · 100 with a level · 0 problems".
pub(super) fn sample_counts(totals: &PreviewTotals) -> String {
    let records = match totals.records {
        1 => "1 record".to_owned(),
        count => format!("{} records", grouped(count)),
    };
    let problems = totals
        .timestamps
        .invalid
        .saturating_add(totals.severities.unrecognized)
        .saturating_add(totals.fields.iter().map(|field| field.invalid).sum());
    let problems = match problems {
        1 => "1 problem".to_owned(),
        count => format!("{} problems", grouped(count)),
    };
    let mut parts = vec![
        records,
        format!("{} on the timeline", grouped(totals.timestamps.read)),
    ];
    if totals.timestamps.unplaced > 0 {
        parts.push(format!(
            "{} without a place in time",
            grouped(totals.timestamps.unplaced)
        ));
    }
    parts.push(format!("{} with a level", grouped(totals.severities.read)));
    parts.push(problems);
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use logsy_model::ByteOffset;
    use logsy_parser::{SeverityTotals, TimestampTotals};

    use super::*;

    fn span(start: u64, end: u64) -> ByteSpan {
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end))
            .unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn a_span_is_found_in_its_line_only_if_it_is_all_there() {
        let text = "2025-01-01 00:00:00.000Z [INFO] a";
        assert_eq!(in_line(text, 100, span(100, 124)), Some(0..24));
        assert_eq!(in_line(text, 100, span(126, 130)), Some(26..30));
        assert_eq!(in_line(text, 100, span(99, 104)), None, "before the line");
        assert_eq!(in_line(text, 100, span(130, 200)), None, "past its start");
        assert_eq!(in_line("é", 0, span(0, 1)), None, "in a character");
    }

    #[test]
    fn the_counts_say_what_is_placed_and_what_is_wrong() {
        let totals = PreviewTotals {
            records: 100,
            timestamps: TimestampTotals {
                read: 98,
                invalid: 2,
                ..TimestampTotals::default()
            },
            severities: SeverityTotals {
                read: 98,
                ..SeverityTotals::default()
            },
            ..PreviewTotals::default()
        };
        assert_eq!(
            sample_counts(&totals),
            "100 records · 98 on the timeline · 98 with a level · 2 problems"
        );
        let unplaced = PreviewTotals {
            records: 1,
            timestamps: TimestampTotals {
                unplaced: 1,
                ..TimestampTotals::default()
            },
            ..PreviewTotals::default()
        };
        assert_eq!(
            sample_counts(&unplaced),
            "1 record · 0 on the timeline · 1 without a place in time · 0 with a level · 0 \
             problems"
        );
    }
}
