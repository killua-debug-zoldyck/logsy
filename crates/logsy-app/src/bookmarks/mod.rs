//! Bookmarks on physical lines and logical events, with notes.

mod bookmark;
mod bookmark_entry;
mod bookmark_error;
mod bookmark_limit;
mod bookmark_set;
mod mark_digest;
mod marked;

pub use bookmark::{Bookmark, ListedBookmark, Toggled};
pub use bookmark_entry::RestoredBookmark;
pub(crate) use bookmark_entry::{BookmarkCheck, BookmarkEntry};
pub use bookmark_error::BookmarkError;
pub use bookmark_limit::{BookmarkLimit, DEFAULT_MAX_BOOKMARKS, MAX_BOOKMARKS_CEILING};
pub use bookmark_set::Bookmarks;
pub use mark_digest::mark_digest;
pub use marked::Marked;
