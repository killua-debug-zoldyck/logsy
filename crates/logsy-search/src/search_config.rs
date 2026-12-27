use crate::SearchError;

/// Default bytes read at a time, **provisional until benchmarks**
/// confirm it.
pub const DEFAULT_SEARCH_CHUNK_LEN: usize = 64 * 1024;

/// Largest read chunk: the default read limit of `logsy_io::ReadLimits`, so a
/// valid configuration never exceeds a default reader's limit.
pub const MAX_SEARCH_CHUNK_LEN: usize = logsy_io::DEFAULT_MAX_READ_LEN;

/// Default number of bytes of one line that are searched, **provisional
/// until benchmarks** confirm it. Longer lines are searched in their
/// first bytes and counted in
/// [`SearchSummary::truncated_lines`](crate::SearchSummary::truncated_lines).
pub const DEFAULT_MAX_LINE_LEN: usize = 1024 * 1024;

/// Largest configurable line length, which bounds the memory of one search.
pub const MAX_LINE_LEN_CEILING: usize = 64 * 1024 * 1024;

/// Default length of the segments that one source is split into and
/// searched in parallel, **provisional**: chosen by the measurements in
/// `docs/how-it-works/performance.html` ("Parallel search").
pub const DEFAULT_SEGMENT_LEN: usize = 1024 * 1024;

/// Largest configurable segment length.
pub const MAX_SEGMENT_LEN: usize = 1024 * 1024 * 1024;

/// Validated resource limits of one source search. Each segment being
/// searched holds at most `max_line_len + chunk_len` bytes of the source,
/// plus the decoded line and the matches it keeps; see
/// [`search_source`](crate::search_source) for how many there are at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchConfig {
    chunk_len: usize,
    max_line_len: usize,
    segment_len: usize,
}

impl SearchConfig {
    /// A configuration reading `chunk_len` bytes at a time and searching at
    /// most `max_line_len` bytes of each line.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::InvalidConfig`] if `chunk_len` is outside
    /// `1..=MAX_SEARCH_CHUNK_LEN` or `max_line_len` outside
    /// `1..=MAX_LINE_LEN_CEILING`.
    pub fn new(chunk_len: usize, max_line_len: usize) -> Result<Self, SearchError> {
        check("read chunk length", chunk_len, MAX_SEARCH_CHUNK_LEN)?;
        check("maximum line length", max_line_len, MAX_LINE_LEN_CEILING)?;
        Ok(Self {
            chunk_len,
            max_line_len,
            segment_len: DEFAULT_SEGMENT_LEN,
        })
    }

    /// The same configuration with segments of `segment_len` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::InvalidConfig`] if `segment_len` is outside
    /// `1..=MAX_SEGMENT_LEN`.
    pub fn with_segment_len(self, segment_len: usize) -> Result<Self, SearchError> {
        check("segment length", segment_len, MAX_SEGMENT_LEN)?;
        Ok(Self {
            segment_len,
            ..self
        })
    }

    /// Bytes read at a time.
    pub fn chunk_len(&self) -> usize {
        self.chunk_len
    }

    /// Bytes of one line that are searched.
    pub fn max_line_len(&self) -> usize {
        self.max_line_len
    }

    /// Bytes of the source in one segment: a line is searched with the
    /// segment it starts in.
    pub fn segment_len(&self) -> usize {
        self.segment_len
    }
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            chunk_len: DEFAULT_SEARCH_CHUNK_LEN,
            max_line_len: DEFAULT_MAX_LINE_LEN,
            segment_len: DEFAULT_SEGMENT_LEN,
        }
    }
}

fn check(setting: &'static str, value: usize, max: usize) -> Result<(), SearchError> {
    if (1..=max).contains(&value) {
        Ok(())
    } else {
        Err(SearchError::InvalidConfig {
            setting,
            value,
            min: 1,
            max,
        })
    }
}
