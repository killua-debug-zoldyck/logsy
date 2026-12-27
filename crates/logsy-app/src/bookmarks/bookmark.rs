use crate::{LinePosition, Marked};

/// A bookmarked physical line: where it was in one file generation of one
/// source. It holds a position only, never log text.
pub type Bookmark = LinePosition;

/// A bookmark as [`Bookmarks::iter`](crate::Bookmarks::iter) lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ListedBookmark<'a> {
    /// What is marked, exactly as it was set.
    pub marked: Marked,
    /// The line it is on, or starts on.
    pub bookmark: Bookmark,
    /// Whether the place is no longer what it was: the source moved to a
    /// later file generation (rotation, truncation or replacement), or the
    /// bookmarked bytes were found to be others when the bookmark was
    /// restored. The line number and offset must then not be used to go to a
    /// line of the current file.
    pub stale: bool,
    /// Whether nobody can tell, because the source could not be opened since
    /// the bookmark was restored. It must not be used either until then.
    pub unverified: bool,
    /// The user's note. It is the user's own text and may hold anything,
    /// control characters included.
    pub annotation: Option<&'a str>,
}

/// What [`Bookmarks::toggle`](crate::Bookmarks::toggle) did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Toggled {
    /// It was not bookmarked and now is.
    Added,
    /// It was bookmarked and no longer is.
    Removed,
}
