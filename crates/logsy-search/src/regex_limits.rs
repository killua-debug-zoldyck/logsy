use crate::SearchError;

/// Default limit on the compiled size of one regex, in bytes: the `regex`
/// crate's own default. **Provisional until a benchmark** confirms it.
pub const DEFAULT_REGEX_SIZE_LIMIT: usize = 10 * 1024 * 1024;

/// Default limit on the lazy DFA cache of one regex, in bytes: the `regex`
/// crate's own default. **Provisional until a benchmark** confirms it. Reaching it
/// slows matching (the cache is cleared or a slower engine is used); it is
/// never an error.
pub const DEFAULT_REGEX_DFA_SIZE_LIMIT: usize = 2 * 1024 * 1024;

/// Smallest configurable limit.
pub const MIN_REGEX_SIZE_LIMIT: usize = 1024;

/// Largest configurable limit, which bounds the memory one untrusted pattern
/// can claim.
pub const MAX_REGEX_SIZE_LIMIT: usize = 256 * 1024 * 1024;

/// Validated resource limits for compiling and running one regular
/// expression (`size_limit`, `dfa_size_limit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegexLimits {
    size_limit: usize,
    dfa_size_limit: usize,
}

impl RegexLimits {
    /// Limits of `size_limit` bytes for the compiled regex and
    /// `dfa_size_limit` bytes for its lazy DFA cache.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::InvalidConfig`] if either is outside
    /// `MIN_REGEX_SIZE_LIMIT..=MAX_REGEX_SIZE_LIMIT`.
    pub fn new(size_limit: usize, dfa_size_limit: usize) -> Result<Self, SearchError> {
        check("regex size limit", size_limit)?;
        check("regex DFA size limit", dfa_size_limit)?;
        Ok(Self {
            size_limit,
            dfa_size_limit,
        })
    }

    /// The limit on the compiled regex, in bytes. A pattern that needs more
    /// is rejected with [`PatternError::RegexTooBig`](crate::PatternError::RegexTooBig).
    pub fn size_limit(&self) -> usize {
        self.size_limit
    }

    /// The limit on the lazy DFA cache, in bytes.
    pub fn dfa_size_limit(&self) -> usize {
        self.dfa_size_limit
    }
}

impl Default for RegexLimits {
    fn default() -> Self {
        Self {
            size_limit: DEFAULT_REGEX_SIZE_LIMIT,
            dfa_size_limit: DEFAULT_REGEX_DFA_SIZE_LIMIT,
        }
    }
}

fn check(setting: &'static str, value: usize) -> Result<(), SearchError> {
    if (MIN_REGEX_SIZE_LIMIT..=MAX_REGEX_SIZE_LIMIT).contains(&value) {
        Ok(())
    } else {
        Err(SearchError::InvalidConfig {
            setting,
            value,
            min: MIN_REGEX_SIZE_LIMIT,
            max: MAX_REGEX_SIZE_LIMIT,
        })
    }
}
