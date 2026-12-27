use std::error::Error;
use std::fmt;

use logsy_search::{RegexLimits, ResultCap, SearchConfig};

/// Bounds of a search and of what is kept of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchLimits {
    /// How the file is read, and how much of a line is searched.
    pub reading: SearchConfig,
    /// How large a regular expression may become.
    pub regex: RegexLimits,
    /// How many matches are kept.
    pub cap: ResultCap,
    /// How much of a line the list of results shows.
    pub text: ResultTextLimit,
}

/// Default most source bytes of a line in the list of results, 1 KiB: more
/// than fits on a screen. **Provisional**: the maintainer must confirm it.
pub const DEFAULT_RESULT_TEXT_BYTES: usize = 1024;
/// Fewest bytes that can be configured: a few words around a match.
pub const MIN_RESULT_TEXT_BYTES: usize = 64;
/// Most bytes that can be configured, 64 KiB.
pub const MAX_RESULT_TEXT_BYTES: usize = 64 * 1024;

/// The validated most source bytes of a line that the list of results shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultTextLimit(usize);

impl ResultTextLimit {
    /// Shows at most `bytes` of a line.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidResultTextLimit`] if `bytes` is outside
    /// `MIN_RESULT_TEXT_BYTES..=MAX_RESULT_TEXT_BYTES`.
    pub fn new(bytes: usize) -> Result<Self, InvalidResultTextLimit> {
        if (MIN_RESULT_TEXT_BYTES..=MAX_RESULT_TEXT_BYTES).contains(&bytes) {
            Ok(Self(bytes))
        } else {
            Err(InvalidResultTextLimit { requested: bytes })
        }
    }

    /// The number of bytes.
    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for ResultTextLimit {
    fn default() -> Self {
        Self(DEFAULT_RESULT_TEXT_BYTES)
    }
}

/// A [`ResultTextLimit`] outside its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidResultTextLimit {
    /// What was asked for.
    pub requested: usize,
}

impl fmt::Display for InvalidResultTextLimit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "cannot show {} bytes of each result: choose between {MIN_RESULT_TEXT_BYTES} and \
             {MAX_RESULT_TEXT_BYTES}",
            self.requested
        )
    }
}

impl Error for InvalidResultTextLimit {}
