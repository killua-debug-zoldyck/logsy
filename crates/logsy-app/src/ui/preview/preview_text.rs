//! The words of the preview: its totals, a row and the whole of one record.

use std::fmt::Display;

use logsy_model::ByteSpan;
use logsy_parser::{PreviewRecord, Previewed, Severity};

use crate::{DisplayText, InvalidTexts, LineStart, PreviewReport};

/// Columns of one text of a file that are laid out, and that a screen reader
/// is given; what is longer is said to be cut.
pub(super) const COLUMNS: usize = 1_000;
/// The part of a row that is its level.
pub(super) const LEVEL_PART: usize = 2;

pub(super) const STALE: &str = "The file was rotated, truncated or replaced since this preview. \
                                Go back and preview it again.";

pub(super) fn failed(why: &str) -> String {
    format!("No preview: {}", safe(&why.replace('\n', " ")))
}

/// What is previewed and how often each thing was found or wrong.
pub(super) fn summary(report: &PreviewReport) -> Vec<String> {
    let preview = &report.preview;
    let totals = &preview.totals;
    let from = match report.from_line {
        Some(line) => format!("from line {line}; the lines before it are not looked at"),
        None => "from the start".to_owned(),
    };
    let mut lines = vec![format!("Profile: {}, {from}", safe(&preview.name))];
    let count = totals.records;
    lines.push(match (count, preview.complete) {
        (0, _) => "No records: there is nothing to read.".to_owned(),
        (_, false) => format!("The first {count} records; there are more."),
        (1, true) => "1 record, which is all.".to_owned(),
        (_, true) => format!("All {count} records."),
    });
    if count == 0 {
        return lines;
    }
    let times = totals.timestamps;
    let timed = times.read + times.missing + times.invalid + times.unplaced;
    lines.push(if timed == 0 {
        "Timestamps: the profile has no rule for them.".to_owned()
    } else {
        format!(
            "Timestamps: {} read, {} missing, {} not in the format, {} without a place in time.",
            times.read, times.missing, times.invalid, times.unplaced
        )
    });
    let levels = totals.severities;
    lines.push(if levels.read + levels.missing + levels.unrecognized == 0 {
        "Levels: the profile has no rule for them.".to_owned()
    } else {
        format!(
            "Levels: {} read, {} missing, {} not known.",
            levels.read, levels.missing, levels.unrecognized
        )
    });
    for field in &totals.fields {
        lines.push(format!(
            "Field {}: {} with a value, {} missing, {} not of its type.",
            safe(&field.name),
            field.values,
            field.missing,
            field.invalid
        ));
    }
    let records = |count| if count == 1 { "record" } else { "records" };
    if totals.headless > 0 {
        let headless = totals.headless;
        let records = records(headless);
        lines.push(format!(
            "{headless} {records} of lines before the first record start."
        ));
    }
    if totals.truncated > 0 {
        let cut = totals.truncated;
        lines.push(format!("{cut} {} read in part.", records(cut)));
    }
    lines
}

/// The parts of the row of one record: line, time, level, then the rest.
pub(super) fn row(report: &PreviewReport, index: usize) -> Vec<String> {
    let Some(record) = report.preview.records.get(index) else {
        return Vec::new();
    };
    // As wide as the last one, so that the columns stand under each other.
    let last = report.preview.records.last().unwrap_or(record);
    let width = last.event.lines().first().to_string().len();
    let mut parts = vec![
        format!("line {:>width$}", record.event.lines().first()),
        time(record),
        level(record),
    ];
    parts.extend(flags(record));
    parts.extend(fields(report, record).map(|field| field.short));
    parts.push(first_line(report, index));
    parts
}

/// Everything of the marked record, a line for each thing, with the bytes it
/// was taken from and the text of what is wrong.
pub(super) fn record(report: &PreviewReport, marked: Option<usize>) -> Vec<String> {
    let Some((index, record)) =
        marked.and_then(|index| Some((index, report.preview.records.get(index)?)))
    else {
        return Vec::new();
    };
    let none = InvalidTexts::default();
    let wrong = report.invalid.get(index).unwrap_or(&none);
    let lines = record.event.lines();
    let mut all = vec![format!("Record at line {}", lines.first())];
    if lines.count() > 1 {
        all.push(format!("It has {} lines.", lines.count()));
    }
    all.extend(flags(record));
    // A value needs its name here; what is wrong has it already.
    let named = |name: &str, is_value: bool, text: String| match is_value {
        true => format!("{name}: {text}"),
        false => text,
    };
    let timed = record.timestamp.value().is_some();
    let time = named("Time", timed, time(record));
    all.push(time + &taken_from(&record.timestamp, wrong.timestamp.as_ref()));
    let levelled = record.severity.value().is_some();
    let level = named("Level", levelled, level(record));
    all.push(level + &taken_from(&record.severity, wrong.severity.as_ref()));
    all.extend(fields(report, record).map(|field| {
        let text = wrong.fields.get(field.number).and_then(Option::as_ref);
        field.long + &taken_from(field.found, text)
    }));
    all.push(format!("First line: {}", first_line(report, index)));
    all
}

/// The wrong text, if there is one, and the bytes that were looked at.
fn taken_from<T, E>(found: &Previewed<T, E>, wrong: Option<&Result<LineStart, String>>) -> String {
    let (Previewed::Value { span, .. } | Previewed::Invalid { span, .. }) = found else {
        return String::new();
    };
    let text = match wrong {
        Some(Ok(text)) => format!(": \"{}\"", cut(&text.text, text.is_cut_off, "cut")),
        Some(Err(why)) => format!(": cannot be read: {}", safe(why)),
        None => String::new(),
    };
    format!("{text} ({})", place(*span))
}

fn place(span: ByteSpan) -> String {
    let (start, len) = (span.start().get(), span.len());
    let bytes = if len == 1 { "byte" } else { "bytes" };
    format!("{len} {bytes} from byte {start}")
}

fn time(record: &PreviewRecord) -> String {
    match &record.timestamp {
        Previewed::Value { value, .. } => value.instant().to_string(),
        Previewed::Missing => "time: no timestamp found".to_owned(),
        Previewed::Invalid { error, .. } => wrong("time", error),
        Previewed::NotDefined => "time: the profile has no rule".to_owned(),
    }
}

fn level(record: &PreviewRecord) -> String {
    match &record.severity {
        Previewed::Value { value, .. } => Severity::name(*value).to_uppercase(),
        Previewed::Missing => "level: none found".to_owned(),
        Previewed::Invalid { error, .. } => wrong("level", error),
        Previewed::NotDefined => "level: the profile has no rule".to_owned(),
    }
}

fn flags(record: &PreviewRecord) -> impl Iterator<Item = String> {
    let headless = record
        .headless
        .then_some("lines before the first record start");
    let truncated = record.truncated.then_some("read in part");
    headless.into_iter().chain(truncated).map(str::to_owned)
}

/// One field of one record.
struct Field<'a> {
    number: usize,
    found: &'a Previewed<logsy_parser::PreviewValue, &'static str>,
    /// Its line of the record.
    long: String,
    /// Its part of the row.
    short: String,
}

fn fields<'a>(
    report: &'a PreviewReport,
    record: &'a PreviewRecord,
) -> impl Iterator<Item = Field<'a>> {
    let names = report.preview.totals.fields.iter();
    names
        .zip(&record.fields)
        .enumerate()
        .map(|(number, (total, found))| {
            let name = safe(&total.name);
            let (said, short) = match found {
                Previewed::Value { value, .. } => {
                    let value = cut(&value.value.to_string(), value.cut, "cut");
                    (value.clone(), format!("{name}={value}"))
                }
                Previewed::Missing => ("missing".to_owned(), format!("{name}: missing")),
                Previewed::Invalid { error, .. } => (safe(error), wrong(&name, error)),
                Previewed::NotDefined => ("no rule".to_owned(), format!("{name}: no rule")),
            };
            Field {
                number,
                found,
                long: format!("Field {name}: {said}"),
                short,
            }
        })
}

fn wrong(what: &str, error: &impl Display) -> String {
    format!("{what}: {}", safe(&error.to_string()))
}

fn first_line(report: &PreviewReport, index: usize) -> String {
    match report.lines.get(index) {
        Some(Ok(line)) => cut(&line.text, line.is_cut_off, "cut off"),
        Some(Err(why)) => format!("cannot be read: {}", safe(why)),
        None => String::new(),
    }
}

/// A text of a file as it is drawn. `sign` follows it if it was shortened,
/// by what read it (`was_cut`) or here.
fn cut(text: &str, was_cut: bool, sign: &str) -> String {
    let drawn = DisplayText::new(text, 0, COLUMNS);
    let is_cut = was_cut || DisplayText::columns(text) > COLUMNS;
    let mut drawn = drawn.text().to_owned();
    if is_cut {
        drawn = format!("{drawn} ({sign})");
    }
    drawn
}

/// Names and reasons can quote files.
fn safe(text: &str) -> String {
    cut(text, false, "cut")
}
