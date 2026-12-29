//! The editor's table of fields: for each field of the profile, how many of
//! the sample's records have a value and the first value found.

use eframe::egui::{Grid, RichText, Ui, vec2};
use logsy_parser::Previewed;

use crate::ui::number_text::grouped;
use crate::ui::{Palette, sizes};
use crate::{DisplayText, PreviewReport};

/// Characters of a first value that are shown.
const VALUE_COLUMNS: usize = 60;

/// One row of the table.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct FieldRow {
    pub(super) name: String,
    /// "100", or "0 · 3 not of its type".
    pub(super) with_value: String,
    /// The first value, or "—".
    pub(super) first: String,
}

/// The rows of `report`'s fields, in the profile's order.
pub(super) fn field_rows(report: &PreviewReport) -> Vec<FieldRow> {
    let totals = &report.preview.totals.fields;
    totals
        .iter()
        .enumerate()
        .map(|(index, field)| {
            let first = report.preview.records.iter().find_map(|record| {
                match record.fields.get(index)? {
                    Previewed::Value { value, .. } => Some(value.value.to_string()),
                    _ => None,
                }
            });
            let mut with_value = grouped(field.values);
            if field.invalid > 0 {
                let invalid = grouped(field.invalid);
                with_value = format!("{with_value} · {invalid} not of its type");
            }
            FieldRow {
                name: safe(&field.name),
                with_value,
                first: first.map_or_else(|| "—".to_owned(), |first| safe(&first)),
            }
        })
        .collect()
}

/// Draws the table of `report`'s fields, if the profile has any.
pub(super) fn draw_field_table(ui: &mut Ui, palette: &Palette, report: &PreviewReport) {
    let rows = field_rows(report);
    if rows.is_empty() {
        return;
    }
    let records = grouped(report.preview.totals.records);
    ui.label(RichText::new(format!("Fields, in the first {records} records")).heading());
    Grid::new("field table")
        .num_columns(3)
        .spacing(vec2(4.0 * sizes::SPACE, sizes::SPACE))
        .striped(false)
        .show(ui, |ui| {
            for heading in ["Field", "With a value", "First value"] {
                ui.label(RichText::new(heading).color(palette.secondary_text));
            }
            ui.end_row();
            for row in &rows {
                ui.label(row.name.as_str());
                ui.label(row.with_value.as_str());
                ui.monospace(row.first.as_str());
                ui.end_row();
            }
        });
    ui.weak("Numeric fields can be charted in the Metrics tab, from a field.");
}

fn safe(text: &str) -> String {
    DisplayText::new(&text.replace('\n', " "), 0, VALUE_COLUMNS)
        .text()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use logsy_model::{
        ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance, SourceId,
    };
    use logsy_parser::{
        FieldTotals, FieldValue, PreviewRecord, PreviewTotals, PreviewValue, ProfilePreview,
    };

    use super::*;

    fn record(fields: Vec<Previewed<PreviewValue, &'static str>>) -> PreviewRecord {
        let span = ByteSpan::new(ByteOffset::new(0), ByteOffset::new(1));
        let span = span.unwrap_or_else(|error| panic!("{error}"));
        let provenance = Provenance::new(SourceId::from_raw(1), FileGeneration::from_raw(1), span);
        let lines = LineRange::new(1, 1).unwrap_or_else(|error| panic!("{error}"));
        PreviewRecord {
            event: EventRef::new(provenance, lines),
            headless: false,
            truncated: false,
            timestamp: Previewed::NotDefined,
            severity: Previewed::NotDefined,
            fields,
        }
    }

    fn value(value: FieldValue) -> Previewed<PreviewValue, &'static str> {
        let span = ByteSpan::new(ByteOffset::new(0), ByteOffset::new(1));
        Previewed::Value {
            value: PreviewValue { value, cut: false },
            span: span.unwrap_or_else(|error| panic!("{error}")),
        }
    }

    #[test]
    fn each_field_has_its_count_and_first_value() {
        let missing = Previewed::Missing;
        let report = PreviewReport {
            preview: ProfilePreview {
                name: "Mine".to_owned(),
                records: vec![
                    record(vec![
                        missing.clone(),
                        value(FieldValue::Text("WEB-04".to_owned())),
                    ]),
                    record(vec![value(FieldValue::Integer(2080)), missing.clone()]),
                ],
                totals: PreviewTotals {
                    records: 2,
                    fields: vec![
                        FieldTotals {
                            name: "time_taken".to_owned(),
                            values: 1,
                            missing: 0,
                            invalid: 1,
                        },
                        FieldTotals {
                            name: "host".to_owned(),
                            values: 1,
                            ..FieldTotals::default()
                        },
                        FieldTotals {
                            name: "none".to_owned(),
                            ..FieldTotals::default()
                        },
                    ],
                    ..PreviewTotals::default()
                },
                complete: true,
            },
            lines: Vec::new(),
            invalid: Vec::new(),
            from_line: None,
        };
        let rows = field_rows(&report);
        let row = |name: &str, with_value: &str, first: &str| FieldRow {
            name: name.to_owned(),
            with_value: with_value.to_owned(),
            first: first.to_owned(),
        };
        assert_eq!(
            rows,
            [
                row("time_taken", "1 · 1 not of its type", "2080"),
                row("host", "1", "WEB-04"),
                row("none", "0", "—"),
            ]
        );
    }
}
