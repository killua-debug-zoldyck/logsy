//! The sources that a task over all of them reads, and those it leaves out
//! with why: the open ones whose choice of profile and zone can be used.

use std::fmt;

use logsy_model::{CancellationToken, SourceId};
use logsy_parser::ProfileLimits;

use super::SourceReading;
use super::reading_choice::check_needs;
use crate::{OpenFile, ReadingChoice, ReadingChoiceError, ReadingProblem};

/// A source that is not read, with why.
#[derive(Debug)]
pub struct LeftOutSource {
    /// The source.
    pub source: SourceId,
    /// Its name.
    pub label: String,
    /// Why.
    pub reason: LeftOutReason,
}

/// Why a source is not read.
#[derive(Debug)]
pub enum LeftOutReason {
    /// Its choice of profile and zone cannot be used.
    Reading(ReadingProblem),
    /// It is not open.
    NotOpen(String),
}

impl fmt::Display for LeftOutReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reading(problem) => problem.fmt(formatter),
            Self::NotOpen(why) => write!(formatter, "it is not open: {why}"),
        }
    }
}

/// A source whose reading failed: a task over all sources holds none of its
/// events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedSource {
    /// The source.
    pub source: SourceId,
    /// Its name.
    pub label: String,
    /// Why.
    pub reason: String,
}

/// One open or failed source, as it is when the task starts.
pub(crate) struct SourceToRead {
    pub(crate) source: SourceId,
    pub(crate) label: String,
    pub(crate) reading: ReadingChoice,
    /// The file, or why there is none.
    pub(crate) file: Result<OpenFile, String>,
    pub(crate) is_opening: bool,
}

/// A source that can be read.
pub(crate) struct Readable {
    pub(crate) source: SourceId,
    pub(crate) label: String,
    /// What `reading` was resolved from.
    pub(crate) choice: ReadingChoice,
    pub(crate) reading: SourceReading,
    pub(crate) file: OpenFile,
}

impl Readable {
    /// What its choice lacks for its events to be placed on the timeline, as
    /// [`ReadingChoice::check_placing`] says, from the compiled profile.
    pub(crate) fn lacks(&self) -> Option<ReadingChoiceError> {
        let needs = self.reading.profile.placing_needs();
        let (zone, year) = (
            self.reading.zone.is_some(),
            self.reading.reference_year.is_some(),
        );
        check_needs(needs, zone, year).err()
    }
}

/// Compiles the profile of each of `sources` and splits them into those that
/// can be read and those that are left out, in their order; `None` if
/// `cancel` was cancelled. It compiles profiles, so call it on a worker.
pub(crate) fn read_sources(
    sources: Vec<SourceToRead>,
    profiles: &ProfileLimits,
    cancel: &CancellationToken,
) -> Option<(Vec<Readable>, Vec<LeftOutSource>)> {
    let mut readable = Vec::new();
    let mut left_out = Vec::new();
    for source in sources {
        if cancel.is_cancelled() {
            return None;
        }
        let reason = match (source.file, source.reading.resolve(profiles)) {
            (Ok(file), Ok(reading)) => {
                readable.push(Readable {
                    source: source.source,
                    label: source.label,
                    choice: source.reading,
                    reading,
                    file,
                });
                continue;
            }
            // It will be open in a moment; that nothing was chosen stays true.
            (Err(_), Err(problem @ ReadingProblem::NotChosen)) if source.is_opening => {
                LeftOutReason::Reading(problem)
            }
            (Err(why), _) => LeftOutReason::NotOpen(why),
            (Ok(_), Err(problem)) => LeftOutReason::Reading(problem),
        };
        left_out.push(LeftOutSource {
            source: source.source,
            label: source.label,
            reason,
        });
    }
    Some((readable, left_out))
}

#[cfg(test)]
mod tests {
    use logsy_model::SourceId;

    use super::*;

    /// Why a source without a file is left out.
    fn reason(is_opening: bool) -> Option<LeftOutReason> {
        let sources = vec![SourceToRead {
            source: SourceId::from_raw(1),
            label: "a.log".to_owned(),
            reading: ReadingChoice::default(),
            file: Err("no file".to_owned()),
            is_opening,
        }];
        let read = read_sources(
            sources,
            &ProfileLimits::default(),
            &CancellationToken::default(),
        );
        let (_, left_out) = read?;
        left_out.into_iter().next().map(|left| left.reason)
    }

    #[test]
    fn that_nothing_was_chosen_is_said_of_a_file_that_is_still_opening() {
        let opening = reason(true);
        assert!(
            matches!(
                opening,
                Some(LeftOutReason::Reading(ReadingProblem::NotChosen))
            ),
            "{opening:?}"
        );
        let failed = reason(false);
        assert!(
            matches!(failed, Some(LeftOutReason::NotOpen(_))),
            "{failed:?}"
        );
    }
}
