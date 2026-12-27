//! Reads a preview: finds the marked line, runs the parser and reads the start
//! of each record. It reads the file, so it runs as a task.

use std::sync::Arc;

use logsy_index::LineScanner;
use logsy_io::DEFAULT_MAX_READ_LEN;
use logsy_model::{CancellationToken, SourceId};
use logsy_parser::{
    PreviewError, PreviewInput, PreviewLimit, PreviewOutcome, PreviewRange, ProfileLimits,
    SearchConfig, SourceTimeZone, preview_profile,
};

use super::invalid_texts::read_invalid_texts;
use super::{PreviewReport, ProfileFault};
use crate::line_start::read_line_start;
use crate::{
    IndexedSource, OffsetTarget, OpenFile, ReadingChoice, ReadingProblem, ResultTextLimit,
    Selection, SourceNow, go_to_offset,
};

/// Why a preview has nothing to show: in words, and what is wrong in the
/// profile's text if that is why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviewFailure {
    pub(crate) why: String,
    pub(crate) fault: Option<ProfileFault>,
}

impl From<String> for PreviewFailure {
    fn from(why: String) -> Self {
        Self { why, fault: None }
    }
}

/// Everything that a preview reads with.
pub(crate) struct PreviewJob {
    pub(crate) source: SourceId,
    pub(crate) file: OpenFile,
    pub(crate) choice: ReadingChoice,
    /// The mark to start at and the index that knows its line.
    pub(crate) mark: Option<(Selection, Arc<SourceNow>)>,
    pub(crate) config: SearchConfig,
    /// How much of a record's first line is kept.
    pub(crate) text: ResultTextLimit,
}

impl PreviewJob {
    /// `None` if it was cancelled.
    pub(crate) fn run(
        &self,
        cancel: &CancellationToken,
    ) -> Option<Result<PreviewReport, PreviewFailure>> {
        match self.read(cancel) {
            Ok(report) => report.map(Ok),
            Err(failure) => Some(Err(failure)),
        }
    }

    fn read(&self, cancel: &CancellationToken) -> Result<Option<PreviewReport>, PreviewFailure> {
        let text = self.choice.profile.as_deref();
        let profile = text.ok_or_else(|| ReadingProblem::NotChosen.to_string())?;
        let zone = self.choice.time_zone.as_deref();
        let zone = zone
            .map(SourceTimeZone::from_name)
            .transpose()
            .map_err(|error| ReadingProblem::Zone(error).to_string())?;
        let range = match &self.mark {
            None => PreviewRange::Start,
            Some((mark, now)) => match self.marked_range(*mark, now, cancel)? {
                Some(range) => range,
                None => return Ok(None),
            },
        };
        let input = PreviewInput {
            reader: &self.file.reader,
            encoding: self.file.encoding,
            source: self.source,
            generation: self.file.generation,
            zone: zone.as_ref(),
            reference_year: self.choice.reference_year,
        };
        let found = preview_profile(
            profile,
            &ProfileLimits::default(),
            &input,
            range,
            PreviewLimit::default(),
            &self.config,
            cancel,
        );
        let found = found.map_err(|error| PreviewFailure {
            why: error.to_string(),
            fault: match &error {
                PreviewError::Profile(error) => Some(ProfileFault::of(error)),
                _ => None,
            },
        });
        let preview = match found? {
            PreviewOutcome::Previewed(preview) => preview,
            PreviewOutcome::Cancelled => return Ok(None),
        };
        let mut lines = Vec::new();
        let mut invalid = Vec::new();
        for record in &preview.records {
            if cancel.is_cancelled() {
                return Ok(None);
            }
            let start = record.event.span().start();
            let line = read_line_start(&self.file.reader, self.file.encoding, start, self.text);
            lines.push(line.map_err(|error| error.to_string()));
            let (reader, encoding) = (&self.file.reader, self.file.encoding);
            invalid.push(read_invalid_texts(reader, encoding, record, self.text));
        }
        let from_line = match range {
            PreviewRange::Start => None,
            PreviewRange::From { line, .. } => Some(line),
        };
        Ok(Some(PreviewReport {
            preview,
            lines,
            invalid,
            from_line,
        }))
    }

    /// The part from the start of the line of `mark`; `None` if it was
    /// cancelled.
    fn marked_range(
        &self,
        mark: Selection,
        now: &SourceNow,
        cancel: &CancellationToken,
    ) -> Result<Option<PreviewRange>, String> {
        let generation = mark.generation();
        if generation != self.file.generation {
            let current = self.file.generation;
            let error = PreviewError::StaleGeneration {
                given: generation,
                current,
            };
            return Err(error.to_string());
        }
        let indexed = IndexedSource {
            source: self.source,
            generation,
            index: &now.index,
            reader: &now.reader,
        };
        let chunk = DEFAULT_MAX_READ_LEN.min(now.reader.limits().max_read_len());
        let scanner = LineScanner::new(chunk);
        let found = scanner.and_then(|scanner| {
            let mut scanner = scanner.cancelled_by(cancel.clone());
            go_to_offset(&indexed, &mut scanner, mark.active())
        });
        match found.map_err(|error| error.to_string())? {
            OffsetTarget::At { line, .. } => Ok(Some(PreviewRange::From {
                generation,
                line: line.line,
                offset: line.offset,
                end: None,
            })),
            OffsetTarget::Pending { .. } => {
                Err("the marked line is not indexed yet; try again in a moment".to_owned())
            }
            OffsetTarget::PastEnd { .. } => {
                Err("the marked place is past the end of the file".to_owned())
            }
            OffsetTarget::Cancelled => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use logsy_index::{CheckpointInterval, FollowedIndex};
    use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
    use logsy_model::FileGeneration;
    use logsy_parser::BuiltinProfile;

    use super::*;
    use crate::FollowView;

    #[test]
    fn a_marked_line_that_is_not_indexed_yet_says_so() {
        let path = std::env::temp_dir().join(format!("logsy-pending-{}.log", std::process::id()));
        std::fs::write(&path, "a\nb\nc\n").unwrap();
        let reader = Arc::new(PositionedReader::open(&path, ReadLimits::default()).unwrap());
        let encoding = detect_source_encoding(&reader, EncodingChoice::Detect).unwrap();
        let (source, generation) = (SourceId::from_raw(1), FileGeneration::from_raw(1));
        let mut index = FollowedIndex::new(generation, CheckpointInterval::default(), encoding);
        // Only the first line has been looked at.
        index.append(generation, b"a\n").unwrap();
        let now = SourceNow {
            index,
            reader: Arc::clone(&reader),
            source_len: 6,
            indexed_bytes: 2,
            line_count: 1,
            live: FollowView::new(source, generation),
            reset: None,
            problem: None,
        };
        let at = logsy_model::ByteOffset::new(4);
        let mut choice = ReadingChoice::default();
        choice.set_builtin(Some(BuiltinProfile::GenericText));
        let job = PreviewJob {
            source,
            file: OpenFile {
                reader,
                encoding,
                generation,
                changed: None,
                quality: None,
            },
            choice,
            mark: Some((Selection::new(source, generation, at, at), Arc::new(now))),
            config: SearchConfig::default(),
            text: ResultTextLimit::default(),
        };
        let answer = job.run(&CancellationToken::new());
        std::fs::remove_file(&path).unwrap();
        let why = "the marked line is not indexed yet; try again in a moment";
        assert_eq!(answer, Some(Err(PreviewFailure::from(why.to_owned()))));
    }

    #[test]
    fn a_cancelled_token_ends_it_without_an_answer() {
        let path = std::env::temp_dir().join(format!("logsy-preview-{}.log", std::process::id()));
        std::fs::write(&path, "2026-03-01 09:00:00.000 INFO a\n").unwrap();
        let reader = Arc::new(PositionedReader::open(&path, ReadLimits::default()).unwrap());
        let encoding = detect_source_encoding(&reader, EncodingChoice::Detect).unwrap();
        let mut choice = ReadingChoice::default();
        choice.set_builtin(Some(BuiltinProfile::GenericText));
        let job = PreviewJob {
            source: SourceId::from_raw(1),
            file: OpenFile {
                reader,
                encoding,
                generation: FileGeneration::from_raw(1),
                changed: None,
                quality: None,
            },
            choice,
            mark: None,
            config: SearchConfig::default(),
            text: ResultTextLimit::default(),
        };
        let token = CancellationToken::new();
        assert!(matches!(job.run(&token), Some(Ok(_))));
        token.cancel();
        let cancelled = job.run(&token);
        std::fs::remove_file(&path).unwrap();
        assert!(cancelled.is_none(), "{cancelled:?}");
    }
}
