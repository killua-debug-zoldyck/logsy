use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, sync_channel};
use std::time::Duration;

use logsy_index::IndexError;
use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken};

use crate::passing_on::PassingOn;
use crate::segment_buffer::SegmentBuffer;
use crate::segment_readers::SegmentReaders;
use crate::segment_search::{SegmentEnd, SegmentSearch};
use crate::{Query, SearchConfig, SearchError, SearchSink};
/// Counts for one source search.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchSummary {
    /// Physical lines searched.
    pub lines: u64,
    /// Matches found and reported.
    pub matches: u64,
    /// Lines longer than the configured maximum, searched only in their
    /// first bytes. Never zero when a line was cut, so the cut is never
    /// silent.
    pub truncated_lines: u64,
    /// The source length when the search started; bytes appended later are
    /// not searched.
    pub searched_bytes: u64,
}

/// How [`search_source`] ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchOutcome {
    /// Every line was searched.
    Complete(SearchSummary),
    /// The match callback asked to stop; the summary covers the lines
    /// searched so far.
    Stopped(SearchSummary),
    /// The cancellation token was cancelled; the summary covers the lines
    /// searched so far. Cancellation is a normal outcome, not an error.
    Cancelled(SearchSummary),
}

/// Segments being searched or waiting to be handed over, per thread of
/// Rayon's pool, **provisional**. Measured on 2026-12-25 (16 threads,
/// `docs/how-it-works/performance.html`, "Parallel search"): one per thread was
/// the fastest with the file in the cache and needed half the memory of
/// two, which were 8% faster reading from the disk; a one-letter search in
/// the window peaked at 206 MiB of private memory with one, 263 MiB with
/// two.
const SEGMENTS_PER_THREAD: usize = 1;

/// How long the searching thread waits for a segment before it checks the
/// caller's token again, which bounds how late a cancellation reaches
/// segments that are skipping the tail of an overlong line.
const WAIT_SLICE: Duration = Duration::from_millis(10);

/// Searches every line of `reader`'s source, decoded from `encoding`, for
/// `query`, and passes each match to `sink` in source order until it breaks
/// or `cancel` is cancelled. Progress goes to the sink about once per read
/// chunk, so a caller can show results and progress while the search runs.
///
/// # Parallel segments
///
/// The source is split into segments of [`SearchConfig::segment_len`]
/// bytes, searched in parallel on Rayon's global pool, all threads (ADR
/// 0002); a line belongs to the segment where it starts. The calling thread
/// searches the first segment itself, passing its matches straight to the
/// sink, so the first matches come as soon as one thread would find them;
/// then it hands each later segment's matches to the sink once every
/// earlier segment has been handed over, with line numbers moved on by the
/// earlier segments' lines, so the sink sees exactly what one thread would
/// have found, in the same order, and `sink` never leaves the calling
/// thread. At most as many segments as the pool has threads are searched or
/// waiting at once, besides the one on the calling thread.
/// Called from a thread of the pool (as [`search_sources`](crate::search_sources)
/// does), the search runs other work of the pool while it waits, so sources
/// searched together share the pool and cannot block each other.
///
/// # Memory
///
/// Bounded whatever the file size: each segment being searched or waiting
/// holds its read buffer (`max_line_len + chunk_len` bytes at most) and at
/// most 65,536 matches (56 bytes each, 3.5 MiB). A segment that finds more,
/// such as a regex with empty matches, is searched again on the calling
/// thread, which hands its matches straight to the sink. So about
/// `threads × (max_line_len + chunk_len + 5.3 MiB)` are held at most, the
/// matches' room counted half again for the moment it grows: about 100 MiB
/// with the defaults on 16 threads. A one-letter search of a `log-gen` log
/// finds about 43 matches per KiB, about 44,000 in a segment of 1 MiB.
///
/// # Stopping
///
/// `cancel` is checked before every line and every read, so a cancelled
/// search returns after at most the rest of the current line, or one read
/// chunk while skipping the tail of an overlong line (ADR 0002). Once the
/// sink returns `Break` or `cancel` is cancelled, no segment starts and the
/// running ones stop; the function returns only when none is left running.
/// The summary covers exactly what was handed to the sink: after a `Break`
/// or a cancellation from a match, the lines up to that match's line.
///
/// Lines are read through a bounded [`LineStream`](logsy_index::LineStream),
/// so a match never straddles two lines or is affected by read-chunk or
/// segment boundaries. A valid UTF-8 line is matched in place; any other
/// line is decoded with [`logsy_io::decode`] (invalid bytes become U+FFFD)
/// first, which gives the same matches. Every match is reported with the
/// source bytes it came from.
///
/// # Errors
///
/// Returns [`SearchError::Index`] if the source cannot be read or shrinks
/// during the search, after handing over the matches of every segment
/// before the one that failed.
pub fn search_source(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    query: &Query,
    config: &SearchConfig,
    cancel: &CancellationToken,
    sink: &mut impl SearchSink,
) -> Result<SearchOutcome, SearchError> {
    let source_len = reader.current_len().map_err(IndexError::from)?;
    let readers = SegmentReaders::new(reader);
    let search = SegmentSearch {
        readers: &readers,
        encoding,
        query,
        config,
        source_len,
    };
    let mut passing_on = PassingOn::new(
        sink,
        cancel,
        SearchSummary {
            searched_bytes: source_len,
            ..SearchSummary::default()
        },
    );
    let halt = CancellationToken::new();
    let in_flight = rayon::current_num_threads()
        .saturating_mul(SEGMENTS_PER_THREAD)
        .max(1);
    // Each segment sends one result, so a sender never waits.
    let (sender, receiver) = sync_channel(in_flight);
    rayon::in_place_scope(|scope| {
        let mut segments = Segments::new(source_len, config.segment_len());
        let mut waiting = VecDeque::with_capacity(in_flight);
        // Searched here, straight into the sink, so that the first matches
        // come as soon as one thread would find them, however slow reads are.
        let mut on_this_thread = segments.next();
        let result = loop {
            if cancel.is_cancelled() {
                break Ok(SearchOutcome::Cancelled(passing_on.total()));
            }
            while waiting.len() < in_flight
                && let Some(segment) = segments.next()
            {
                let index = segments.started - 1;
                let (search, halt, sender) = (&search, &halt, sender.clone());
                scope.spawn(move |_| {
                    // The receiver outlives the scope, so this cannot fail.
                    let _ = sender.send((index, worked(search, segment, halt, cancel)));
                });
                waiting.push_back((segment, None));
            }
            if let Some(segment) = on_this_thread.take() {
                match passing_on.search_here(&search, segment, &halt) {
                    Ok(ControlFlow::Continue(())) => continue,
                    Ok(ControlFlow::Break(outcome)) => break Ok(outcome),
                    Err(error) => break Err(error),
                }
            }
            // The next segment to hand over, once it is done.
            let ready = match waiting.front_mut() {
                None => break Ok(SearchOutcome::Complete(passing_on.total())),
                Some((segment, result)) => result.take().map(|result| (*segment, result)),
            };
            let Some((segment, result)) = ready else {
                let first = segments.started - waiting.len() as u64;
                match receive(&receiver, cancel) {
                    Some((index, result)) => waiting[(index - first) as usize].1 = Some(result),
                    None => break Ok(SearchOutcome::Cancelled(passing_on.total())),
                }
                continue;
            };
            waiting.pop_front();
            let flow = match result {
                Ok(Worked::Found(found, counts)) => Ok(passing_on.hand_over(found, counts)),
                Ok(Worked::Overflowed) => passing_on.search_here(&search, segment, &halt),
                Ok(Worked::Cancelled) => Ok(ControlFlow::Break(SearchOutcome::Cancelled(
                    passing_on.total(),
                ))),
                Err(error) => Err(error),
            };
            match flow {
                Ok(ControlFlow::Continue(())) => {}
                Ok(ControlFlow::Break(outcome)) => break Ok(outcome),
                Err(error) => break Err(error),
            }
        };
        // Running segments stop at their next line or read; the scope
        // waits for them before it returns.
        halt.cancel();
        result
    })
}

/// What a worker made of one segment.
enum Worked {
    /// Every line was searched: what it found, and its counts.
    Found(SegmentBuffer, SearchSummary),
    /// It found more matches than a worker keeps.
    Overflowed,
    /// A token was cancelled.
    Cancelled,
}

fn worked(
    search: &SegmentSearch<'_>,
    segment: ByteSpan,
    halt: &CancellationToken,
    cancel: &CancellationToken,
) -> Result<Worked, SearchError> {
    let mut found = SegmentBuffer::default();
    let mut counts = SearchSummary::default();
    Ok(
        match search.run(segment, halt, cancel, &mut counts, &mut found)? {
            SegmentEnd::Complete => Worked::Found(found, counts),
            SegmentEnd::Stopped => Worked::Overflowed,
            SegmentEnd::Cancelled => Worked::Cancelled,
        },
    )
}

/// The next segment's result, or `None` once `cancel` is cancelled. Inside
/// Rayon's pool, other work of the pool runs while it waits, so a thread
/// waiting for its segments never keeps them, or another source's, from
/// running.
fn receive<T>(receiver: &Receiver<T>, cancel: &CancellationToken) -> Option<T> {
    loop {
        match receiver.try_recv() {
            Ok(result) => return Some(result),
            // The search holds a sender until it returns.
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => {}
        }
        if cancel.is_cancelled() {
            return None;
        }
        if rayon::yield_now() == Some(rayon::Yield::Executed) {
            continue;
        }
        match receiver.recv_timeout(WAIT_SLICE) {
            Ok(result) => return Some(result),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
        }
    }
}

/// The segments of a source, in order.
struct Segments {
    source_len: u64,
    segment_len: u64,
    /// How many segments have been given out.
    started: u64,
}

impl Segments {
    fn new(source_len: u64, segment_len: usize) -> Self {
        Self {
            source_len,
            segment_len: segment_len as u64,
            started: 0,
        }
    }
}

impl Iterator for Segments {
    type Item = ByteSpan;

    fn next(&mut self) -> Option<ByteSpan> {
        let start = self.started.checked_mul(self.segment_len)?;
        if start >= self.source_len {
            return None;
        }
        let end = start.saturating_add(self.segment_len).min(self.source_len);
        self.started += 1;
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)).ok()
    }
}
