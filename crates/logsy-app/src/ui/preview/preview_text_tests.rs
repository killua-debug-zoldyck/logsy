//! The words that a log on disk does not easily bring about.

use logsy_model::{
    ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance, SourceId,
};
use logsy_parser::{
    FieldTotals, FieldValue, PreviewRecord, PreviewTotals, PreviewValue, Previewed, ProfilePreview,
};

use super::preview_text::{record, row, summary};
use crate::{InvalidTexts, LineStart, PreviewReport};

/// One record that was read in part, of a profile with one field and no rule
/// for a time or a level.
fn report(line: Result<LineStart, String>) -> PreviewReport {
    let span = ByteSpan::new(ByteOffset::new(0), ByteOffset::new(4)).unwrap();
    let provenance = Provenance::new(SourceId::from_raw(1), FileGeneration::from_raw(1), span);
    let records = vec![PreviewRecord {
        event: EventRef::new(provenance, LineRange::new(7, 1).unwrap()),
        headless: false,
        truncated: true,
        timestamp: Previewed::NotDefined,
        severity: Previewed::NotDefined,
        fields: vec![Previewed::Value {
            value: PreviewValue {
                value: FieldValue::Text("long".to_owned()),
                cut: true,
            },
            span,
        }],
    }];
    let totals = PreviewTotals {
        records: 1,
        truncated: 1,
        fields: vec![FieldTotals {
            name: "blob".to_owned(),
            values: 1,
            ..FieldTotals::default()
        }],
        ..PreviewTotals::default()
    };
    PreviewReport {
        preview: ProfilePreview {
            name: "mine".to_owned(),
            records,
            totals,
            complete: true,
        },
        lines: vec![line],
        invalid: vec![InvalidTexts::default()],
        from_line: None,
    }
}

#[test]
fn what_is_cut_or_read_in_part_or_has_no_rule_is_said() {
    let report = report(Ok(LineStart {
        text: "start".to_owned(),
        is_cut_off: true,
    }));
    let summary = summary(&report);
    for expected in [
        "1 record, which is all.",
        "Timestamps: the profile has no rule for them.",
        "Levels: the profile has no rule for them.",
        "1 record read in part.",
    ] {
        assert!(summary.iter().any(|line| line == expected), "{summary:?}");
    }
    assert_eq!(
        row(&report, 0),
        [
            "line 7",
            "time: the profile has no rule",
            "level: the profile has no rule",
            "read in part",
            "blob=long (cut)",
            "start (cut off)",
        ]
    );
    let whole = record(&report, Some(0));
    assert!(
        whole.contains(&"Field blob: long (cut) (4 bytes from byte 0)".to_owned()),
        "{whole:?}"
    );
}

#[test]
fn a_first_line_that_cannot_be_read_says_why() {
    let report = report(Err("access is denied".to_owned()));
    let row = row(&report, 0);
    assert_eq!(
        row.last().map(String::as_str),
        Some("cannot be read: access is denied")
    );
    let whole = record(&report, Some(0));
    assert!(whole.contains(&"First line: cannot be read: access is denied".to_owned()));
}

#[test]
fn lines_before_the_first_record_are_flagged_in_the_row_and_the_record() {
    let mut report = report(Err("gone".to_owned()));
    report.preview.records[0].headless = true;
    let flag = "lines before the first record start".to_owned();
    assert!(row(&report, 0).contains(&flag));
    assert!(record(&report, Some(0)).contains(&flag));
}

#[test]
fn a_wrong_text_that_is_shortened_or_cannot_be_read_says_so() {
    let mut report = report(Err("gone".to_owned()));
    let span = ByteSpan::new(ByteOffset::new(2), ByteOffset::new(3)).unwrap();
    report.preview.records[0].severity = Previewed::Invalid {
        span,
        error: "no level",
    };
    report.invalid[0].severity = Some(Ok(LineStart {
        text: "x".to_owned(),
        is_cut_off: true,
    }));
    let shown = record(&report, Some(0));
    let cut = "level: no level: \"x (cut)\" (1 byte from byte 2)".to_owned();
    assert!(shown.contains(&cut), "{shown:?}");
    report.invalid[0].severity = Some(Err("denied".to_owned()));
    let shown = record(&report, Some(0));
    let unread = "level: no level: cannot be read: denied (1 byte from byte 2)".to_owned();
    assert!(shown.contains(&unread), "{shown:?}");
}

#[test]
fn a_name_of_a_field_is_drawn_safely_everywhere() {
    let mut report = report(Err("gone".to_owned()));
    report.preview.totals.fields[0].name = "bl\u{202e}ob".to_owned();
    let mut lines = summary(&report);
    lines.extend(row(&report, 0));
    lines.extend(record(&report, Some(0)));
    let named: Vec<_> = lines.iter().filter(|line| line.contains("ob")).collect();
    assert_eq!(named.len(), 3, "{lines:?}");
    assert!(
        named.iter().all(|line| !line.contains('\u{202e}')),
        "{named:?}"
    );
}
