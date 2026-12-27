use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::{Duration, Instant};

use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{CancellationToken, SourceId};
use logsy_search::{
    HighlightLimit, Highlighter, Query, SearchMatch, SearchOutcome, SearchProgress, SearchSink,
    SourceMatch, search_source,
};

use super::Findings;
use crate::{SearchInput, SearchLimits, UpdateSignal};

/// Matches handed over at once, which bounds how long the lock is held.
const BATCH: usize = 1_024;
/// How often matches and the progress are handed over, unless a batch is full.
const HAND_OVER_EVERY: Duration = Duration::from_millis(50);

/// The search of a whole file, to run as a task.
pub(crate) struct SearchJob {
    pub(crate) source: SourceId,
    pub(crate) reader: Arc<PositionedReader>,
    pub(crate) encoding: ResolvedEncoding,
    pub(crate) input: SearchInput,
    pub(crate) limits: SearchLimits,
    /// Where the matches go.
    pub(crate) findings: Arc<Findings>,
    /// Told when there is something new.
    pub(crate) signal: Arc<UpdateSignal>,
}

impl SearchJob {
    /// Searches until the end, or until `cancel` is cancelled, which is
    /// checked before every line and every read. The bytes that were in the
    /// file at the start are searched. Memory is bounded by the limits.
    ///
    /// # Errors
    ///
    /// Returns the reason, for the user, if the pattern is not valid or the
    /// file cannot be read.
    pub(crate) fn run(&self, cancel: &CancellationToken) -> Result<SearchOutcome, String> {
        let matcher = self
            .input
            .compile(&self.limits.regex)
            .map_err(|error| error.to_string())?;
        let marker = Highlighter::new(vec![matcher.clone()], HighlightLimit::default())
            .map_err(|error| error.to_string())?;
        self.findings.lock().marker = Some(Arc::new(marker));
        self.signal.updated();
        let mut sink = HandOver {
            job: self,
            batch: Vec::new(),
            searched_bytes: 0,
            has_found: false,
            last: Instant::now(),
        };
        let outcome = search_source(
            &self.reader,
            self.encoding,
            &Query::from(matcher),
            &self.limits.reading,
            cancel,
            &mut sink,
        );
        if let Ok(SearchOutcome::Complete(summary)) = &outcome {
            sink.searched_bytes = summary.searched_bytes;
        }
        sink.hand_over();
        outcome.map_err(|error| error.to_string())
    }
}

/// Collects matches and hands them over in batches.
struct HandOver<'a> {
    job: &'a SearchJob,
    batch: Vec<SearchMatch>,
    searched_bytes: u64,
    has_found: bool,
    last: Instant,
}

impl HandOver<'_> {
    fn hand_over(&mut self) {
        {
            let mut found = self.job.findings.lock();
            found.searched_bytes = self.searched_bytes;
            let source = self.job.source;
            for one in self.batch.drain(..) {
                found.results.insert(SourceMatch { source, found: one });
            }
        }
        self.last = Instant::now();
        self.job.signal.updated();
    }
}

impl SearchSink for HandOver<'_> {
    fn on_match(&mut self, found: SearchMatch) -> ControlFlow<()> {
        self.batch.push(found);
        // The first one is not kept waiting.
        if !std::mem::replace(&mut self.has_found, true) || self.batch.len() == BATCH {
            self.hand_over();
        }
        ControlFlow::Continue(())
    }

    fn on_progress(&mut self, progress: SearchProgress) {
        self.searched_bytes = progress.searched_bytes;
        if self.last.elapsed() >= HAND_OVER_EVERY {
            self.hand_over();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use logsy_io::{EncodingChoice, ReadLimits, detect_source_encoding};
    use logsy_model::{ByteOffset, ByteSpan};

    use super::*;

    fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
        result.unwrap_or_else(|error| panic!("{error}"))
    }

    fn job() -> SearchJob {
        let path = std::env::temp_dir().join(format!("logsy-hand-over-{}", std::process::id()));
        must(fs::write(&path, "text"));
        let reader = must(PositionedReader::open(&path, ReadLimits::default()));
        let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
        let _ = fs::remove_file(&path);
        let limits = SearchLimits::default();
        SearchJob {
            source: SourceId::from_raw(1),
            reader: Arc::new(reader),
            encoding,
            input: SearchInput::default(),
            findings: Arc::new(Findings::new(limits.cap, 4)),
            limits,
            signal: Arc::new(UpdateSignal::new(|| {})),
        }
    }

    #[test]
    fn the_first_match_comes_at_once_and_later_ones_in_batches() {
        let job = job();
        let mut sink = HandOver {
            job: &job,
            batch: Vec::new(),
            searched_bytes: 0,
            has_found: false,
            last: Instant::now(),
        };
        let mut found_after = |count: u64| {
            let offset = ByteOffset::new(count);
            let span = must(ByteSpan::new(offset, offset));
            let _ = sink.on_match(SearchMatch {
                line_number: 1,
                line: span,
                matched: span,
                pattern: 0,
            });
            job.findings.lock().results.total()
        };
        assert_eq!(found_after(0), 1);
        for count in 1..BATCH as u64 {
            assert_eq!(found_after(count), 1);
        }
        assert_eq!(found_after(BATCH as u64), 1 + BATCH as u64);
    }
}
