use std::error::Error;
use std::fmt;

/// Default most characters at the start of a line in which its level is looked
/// for: a timestamp, a host, a process and a thread fit before it.
/// **Provisional**: the maintainer must confirm it.
pub const DEFAULT_LEVEL_SEARCH_CHARS: usize = 100;

/// Most characters that can be configured. Further away, a word such as
/// `ERROR` is more often part of the message.
pub const MAX_LEVEL_SEARCH_CHARS: usize = 1_000;

/// How far from the start of a line [`find_level`](crate::find_level) looks,
/// validated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelSearchLimit(usize);

impl LevelSearchLimit {
    /// Looks at the first `chars` characters.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidLevelSearchLimit`] if `chars` is outside
    /// `1..=MAX_LEVEL_SEARCH_CHARS`.
    pub fn new(chars: usize) -> Result<Self, InvalidLevelSearchLimit> {
        if (1..=MAX_LEVEL_SEARCH_CHARS).contains(&chars) {
            Ok(Self(chars))
        } else {
            Err(InvalidLevelSearchLimit { requested: chars })
        }
    }

    /// The number of characters.
    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for LevelSearchLimit {
    fn default() -> Self {
        Self(DEFAULT_LEVEL_SEARCH_CHARS)
    }
}

/// A [`LevelSearchLimit`] outside its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidLevelSearchLimit {
    /// What was asked for.
    pub requested: usize,
}

impl fmt::Display for InvalidLevelSearchLimit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "cannot look for a level in the first {} characters of a line: choose between 1 and \
             {MAX_LEVEL_SEARCH_CHARS}",
            self.requested
        )
    }
}

impl Error for InvalidLevelSearchLimit {}
