use std::error::Error;
use std::fmt;

use logsy_model::{FileGeneration, SourceId};

/// Why a bookmark operation was refused. The bookmarks are unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BookmarkError {
    /// The source is not open.
    UnknownSource {
        /// The source.
        source: SourceId,
    },
    /// The source is already open.
    AlreadyOpen {
        /// The source.
        source: SourceId,
    },
    /// The position or generation is not the one the source is on: the view
    /// shows a file that was rotated, truncated or replaced.
    StaleGeneration {
        /// The generation given.
        given: FileGeneration,
        /// The source's current generation.
        current: FileGeneration,
    },
    /// Physical lines are numbered from 1.
    LineZero,
    /// Adding the bookmark would exceed the limit.
    TooMany {
        /// The limit.
        max: usize,
    },
    /// The bookmark to remove by toggling has a note, which would be lost.
    /// [`Bookmarks::remove`](crate::Bookmarks::remove) removes both.
    Annotated,
    /// There is no such bookmark to annotate.
    NoBookmark,
    /// The note is longer than allowed.
    AnnotationTooLong {
        /// Its length, in bytes.
        len: usize,
        /// The most bytes.
        max: usize,
    },
    /// The limit is outside its allowed range.
    InvalidLimit {
        /// The requested limit.
        requested: usize,
        /// The largest limit allowed; the smallest is 1.
        max: usize,
    },
}

impl fmt::Display for BookmarkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownSource { source } => {
                write!(formatter, "source {} is not open", source.get())
            }
            Self::AlreadyOpen { source } => {
                write!(formatter, "source {} is already open", source.get())
            }
            Self::StaleGeneration { given, current } => write!(
                formatter,
                "file generation {} is not the source's current one ({}): the file was rotated, \
                 truncated or replaced; select the line again",
                given.get(),
                current.get()
            ),
            Self::LineZero => formatter.write_str("line numbers start at 1"),
            Self::TooMany { max } => write!(
                formatter,
                "there are already {max} bookmarks, the most allowed: remove some, or raise \
                 bookmarks.max_bookmarks in settings.toml and start Logsy again"
            ),
            Self::Annotated => formatter.write_str(
                "the bookmark has a note, which would be lost: remove the bookmark from the list \
                 if you do not need it",
            ),
            Self::NoBookmark => formatter.write_str("there is no such bookmark to annotate"),
            Self::AnnotationTooLong { len, max } => write!(
                formatter,
                "the note is {len} bytes long, and at most {max} are allowed: shorten it"
            ),
            Self::InvalidLimit { requested, max } => write!(
                formatter,
                "invalid bookmark limit of {requested}: it must be between 1 and {max}"
            ),
        }
    }
}

impl Error for BookmarkError {}
