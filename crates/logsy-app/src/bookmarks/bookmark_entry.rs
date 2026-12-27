use logsy_io::ByteDigest;

use crate::Marked;

/// One bookmark with everything that is known of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BookmarkEntry {
    pub(crate) marked: Marked,
    /// A digest of its first bytes, to recognise them in a later session.
    pub(crate) digest: Option<ByteDigest>,
    pub(crate) check: BookmarkCheck,
    /// The user's note; never empty.
    pub(crate) annotation: Option<String>,
}

/// What is known of the bytes of a bookmark, in its own file generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BookmarkCheck {
    /// They are what they were, or nothing suggests otherwise.
    Holds,
    /// They are others now, although the file is the same.
    Rewritten,
    /// The source could not be opened since the bookmark was restored.
    Unverified,
}

/// A bookmark read from a workspace and compared with its log, for
/// [`Bookmarks::restore_source`](crate::Bookmarks::restore_source).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoredBookmark(pub(crate) BookmarkEntry);
