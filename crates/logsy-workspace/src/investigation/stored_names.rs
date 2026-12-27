//! The names under which choices are stored. Stored names never change.

use logsy_io::{EncodingChoice, ResetReason, SourceEncoding};
use logsy_parser::{Severity, SeverityFilter};

const ENCODINGS: [EncodingChoice; 4] = [
    EncodingChoice::Detect,
    EncodingChoice::Override(SourceEncoding::Utf8),
    EncodingChoice::Override(SourceEncoding::Utf16Le),
    EncodingChoice::Override(SourceEncoding::Utf16Be),
];

const RESETS: [ResetReason; 3] = [
    ResetReason::Truncated,
    ResetReason::Replaced,
    ResetReason::Reopened,
];

/// The kind of a tab that shows one source.
pub(crate) const SOURCE_TAB: &str = "source";
/// The kind of a tab that shows the timeline.
pub(crate) const TIMELINE_TAB: &str = "timeline";

/// Stands for events without a known level in a severity filter.
const UNKNOWN_SEVERITY: &str = "unknown";

/// Longest text of any name or list of names here, in bytes.
pub(crate) const MAX_NAMES_LEN: usize = 128;

pub(crate) fn encoding_name(choice: EncodingChoice) -> &'static str {
    match choice {
        EncodingChoice::Detect => "detect",
        EncodingChoice::Override(SourceEncoding::Utf8) => "utf-8",
        EncodingChoice::Override(SourceEncoding::Utf16Le) => "utf-16le",
        EncodingChoice::Override(SourceEncoding::Utf16Be) => "utf-16be",
    }
}

pub(crate) fn encoding_named(name: &str) -> Option<EncodingChoice> {
    ENCODINGS
        .into_iter()
        .find(|choice| encoding_name(*choice) == name)
}

pub(crate) fn reset_name(reason: ResetReason) -> &'static str {
    match reason {
        ResetReason::Truncated => "truncated",
        ResetReason::Replaced => "replaced",
        ResetReason::Reopened => "reopened",
    }
}

pub(crate) fn reset_named(name: &str) -> Option<ResetReason> {
    RESETS
        .into_iter()
        .find(|reason| reset_name(*reason) == name)
}

/// The levels that `filter` shows, separated by spaces, such as
/// `error critical unknown`.
pub(crate) fn severities_text(filter: SeverityFilter) -> String {
    let levels = Severity::ALL
        .into_iter()
        .filter(|level| filter.allows(Some(*level)))
        .map(Severity::name);
    let unknown = filter.allows(None).then_some(UNKNOWN_SEVERITY);
    levels.chain(unknown).collect::<Vec<_>>().join(" ")
}

pub(crate) fn severities_named(text: &str) -> Option<SeverityFilter> {
    let mut levels = Vec::new();
    let mut unknown = false;
    for name in text.split_whitespace() {
        if name == UNKNOWN_SEVERITY {
            unknown = true;
        } else {
            let level = Severity::ALL
                .into_iter()
                .find(|level| level.name() == name)?;
            levels.push(level);
        }
    }
    let filter = SeverityFilter::of(&levels);
    Some(if unknown {
        filter.and_unknown()
    } else {
        filter
    })
}

#[cfg(test)]
mod tests {
    use super::{ENCODINGS, RESETS, encoding_name, encoding_named, reset_name, reset_named};

    #[test]
    fn every_name_is_read_back() {
        for choice in ENCODINGS {
            assert_eq!(encoding_named(encoding_name(choice)), Some(choice));
        }
        for reason in RESETS {
            assert_eq!(reset_named(reset_name(reason)), Some(reason));
        }
    }
}
