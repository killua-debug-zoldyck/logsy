//! Shared helpers for bookmark tests.

use std::fmt::Display;

use logsy_app::{Bookmark, BookmarkLimit, Bookmarks, Toggled};
use logsy_model::{ByteOffset, FileGeneration, SourceId};

pub const A: SourceId = SourceId::from_raw(1);
pub const B: SourceId = SourceId::from_raw(2);

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub fn generation(raw: u32) -> FileGeneration {
    FileGeneration::from_raw(raw)
}

/// The bookmark of `line` in generation 0, with an offset derived from it.
pub fn at(source: SourceId, line: u64) -> Bookmark {
    at_generation(source, 0, line)
}

pub fn at_generation(source: SourceId, raw: u32, line: u64) -> Bookmark {
    Bookmark {
        source,
        generation: generation(raw),
        line,
        offset: ByteOffset::new(line.saturating_sub(1) * 100),
    }
}

/// Bookmarks with sources [`A`] and [`B`] open at generation 0.
pub fn two_sources() -> Bookmarks {
    with_limit(BookmarkLimit::default())
}

pub fn with_limit(limit: BookmarkLimit) -> Bookmarks {
    let mut bookmarks = Bookmarks::new(limit);
    must(bookmarks.open_source(A, generation(0)));
    must(bookmarks.open_source(B, generation(0)));
    bookmarks
}

pub fn add(bookmarks: &mut Bookmarks, position: Bookmark) {
    assert_eq!(must(bookmarks.toggle(position)), Toggled::Added);
}

/// Every listed bookmark with its stale flag.
pub fn listed(bookmarks: &Bookmarks) -> Vec<(Bookmark, bool)> {
    bookmarks
        .iter()
        .map(|entry| (entry.bookmark, entry.stale))
        .collect()
}
