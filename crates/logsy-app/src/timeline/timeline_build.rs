//! The task that builds a timeline from the open sources.

use logsy_model::CancellationToken;
use logsy_parser::{
    ProfileLimits, TimelineConfig, TimelineFilter, TimelineInput, TimelineOutcome, build_timeline,
};
use logsy_search::RegexLimits;
use logsy_workspace::SavedTimelineView;

use super::BuiltTimeline;
use crate::source_reading::{SourceToRead, read_sources};
use crate::text_query::text_query;
use crate::{Progress, SearchInput, SourceRead, TimelineTab};

/// The name of the saved text filter.
const TEXT_FILTER: &str = "timeline";

/// Everything a build needs, so that it can run on a worker.
pub(crate) struct BuildRequest {
    /// In the order of the session, which decides between equal times.
    pub(crate) sources: Vec<SourceToRead>,
    pub(crate) filter: TimelineTab,
    /// A text filter to compile, in place of the filter's.
    pub(crate) pattern: Option<SearchInput>,
    pub(crate) config: TimelineConfig,
    pub(crate) profiles: ProfileLimits,
    pub(crate) regex: RegexLimits,
}

/// What the task answers with: `None` if it was cancelled.
pub(crate) type Built = Result<Option<BuiltTimeline>, String>;

/// Compiles the filter and the profiles and reads every source that has a
/// usable one. `compiled` gets the text filter that was compiled from the
/// request's pattern, so that it can be kept.
pub(crate) fn run(
    mut request: BuildRequest,
    cancel: &CancellationToken,
    compiled: impl FnOnce(String),
    mut progress: impl FnMut(Progress),
) -> Built {
    if let Some(pattern) = request.pattern.take() {
        let text = text_query(TEXT_FILTER, &pattern, &request.regex)?.to_text();
        compiled(text.clone());
        request.filter.text = Some(text);
    }
    let filter = filter(request.filter, &request.regex)?;
    let Some((readable, left_out)) = read_sources(request.sources, &request.profiles, cancel)
    else {
        return Ok(None);
    };
    // The lengths before reading: what comes after may be missing.
    let read = readable.iter().map(|one| SourceRead {
        source: one.source,
        label: one.label.clone(),
        generation: one.file.generation,
        // A length that is not known is never exceeded.
        len: one.file.reader.current_len().unwrap_or(u64::MAX),
        reading: one.choice.clone(),
        lacks: one.lacks(),
    });
    let read = read.collect();
    let inputs: Vec<_> = readable
        .iter()
        .map(|one| TimelineInput {
            source: one.reading.timed_source(
                &one.file.reader,
                one.file.encoding,
                one.source,
                one.file.generation,
            ),
            label: &one.label,
        })
        .collect();
    let source_filter = filter.sources.clone();
    let is_filtered = filter.time.is_some() || filter.severity.is_some() || filter.text.is_some();
    let outcome = build_timeline(&inputs, &filter, &request.config, cancel, |at| {
        progress(Progress {
            completed: at.read_bytes,
            total: Some(at.total_bytes),
        });
    });
    Ok(match outcome.map_err(|error| error.to_string())? {
        TimelineOutcome::Built(timeline) => Some(BuiltTimeline {
            timeline,
            left_out,
            read,
            source_filter,
            is_filtered,
        }),
        TimelineOutcome::Cancelled => None,
    })
}

/// The filter that the tab keeps, ready to read with.
fn filter(tab: TimelineTab, limits: &RegexLimits) -> Result<TimelineFilter, String> {
    let sources = tab.sources;
    let saved = SavedTimelineView {
        sources: None,
        time: tab.time,
        severity: tab.severity,
        text: tab.text,
        at: None,
    };
    let filter = saved.filter(&[], limits);
    let filter = filter.map_err(|error| format!("the text filter cannot be used: {error}"))?;
    Ok(TimelineFilter { sources, ..filter })
}
