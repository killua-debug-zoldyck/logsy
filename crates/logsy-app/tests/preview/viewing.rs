//! Helpers: the profile of these tests and a preview that is waited for.

use logsy_app::{PreviewFrom, PreviewReport, PreviewStage, ReadingChoice};
use logsy_model::SourceId;
use logsy_parser::Previewed;

use crate::support::{Bench, some};

/// Seconds since 1970, a level and two fields; lines without a time belong to
/// the record before them.
pub const PROFILE: &str = r#"schema_version = 1
name = "preview"
[timestamp]
pattern = '^(?<timestamp>\S*\d) '
format = "%s"
[severity]
pattern = '^\S+ (?<severity>[A-Z]+)'
[[fields]]
name = "took"
pattern = 'took=(?<took>\S+)'
type = "integer"
unit = "ms"
[[fields]]
name = "user"
pattern = 'user=(?<user>\S+)'
[multiline]
strategy = "timestamp_boundary"
"#;

pub fn with_profile(profile: &str) -> ReadingChoice {
    ReadingChoice {
        profile: Some(profile.to_owned()),
        ..ReadingChoice::default()
    }
}

/// Asks for a preview and waits until it is over.
pub fn preview(bench: &mut Bench, source: SourceId, choice: &ReadingChoice, from: PreviewFrom) {
    bench.bench().preview(source, choice, from);
    wait(bench);
}

pub fn wait(bench: &mut Bench) {
    bench.wait("the preview", |bench| {
        bench
            .preview_state()
            .is_some_and(|preview| preview.stage != PreviewStage::Reading)
    });
}

pub fn report(bench: &mut Bench) -> PreviewReport {
    let stage = some(bench.bench().preview_state()).stage.clone();
    match stage {
        PreviewStage::Ready(report) => *report,
        other => panic!("not ready: {other:?}"),
    }
}

pub fn failure(bench: &mut Bench) -> String {
    let stage = some(bench.bench().preview_state()).stage.clone();
    match stage {
        PreviewStage::Failed(why) => why,
        other => panic!("not failed: {other:?}"),
    }
}

/// Writes `contents`, opens them and previews them from the start with
/// `choice`.
pub fn previewed(contents: &str, choice: &ReadingChoice) -> (Bench, SourceId, PreviewReport) {
    let mut bench = Bench::new();
    let source = bench.log("app.log", contents, ReadingChoice::default());
    preview(&mut bench, source, choice, PreviewFrom::Start);
    let report = report(&mut bench);
    (bench, source, report)
}

/// The seconds of each record that has a time.
pub fn seconds(report: &PreviewReport) -> Vec<Option<i64>> {
    report
        .preview
        .records
        .iter()
        .map(|record| match &record.timestamp {
            Previewed::Value { value, .. } => Some(value.instant().unix_seconds()),
            _ => None,
        })
        .collect()
}

pub fn lines(report: &PreviewReport) -> Vec<String> {
    report
        .lines
        .iter()
        .map(|line| match line {
            Ok(line) => line.text.clone(),
            Err(why) => panic!("{why}"),
        })
        .collect()
}
