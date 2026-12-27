//! Which bookmarks an evidence export takes: only those whose place is
//! known to hold what was bookmarked.

use crate::{Bookmark, ListedBookmark, Marked};

/// The bookmarks of `listed` that are neither stale nor unverified and whose
/// file `is_readable` on their generation, in their order, and how many
/// others there are.
pub(crate) fn current_bookmarks(
    listed: &[ListedBookmark<'_>],
    is_readable: impl Fn(Bookmark) -> bool,
) -> (Vec<Marked>, usize) {
    let current: Vec<Marked> = listed
        .iter()
        .filter(|one| !one.stale && !one.unverified && is_readable(one.bookmark))
        .map(|one| one.marked)
        .collect();
    let left_out = listed.len() - current.len();
    (current, left_out)
}

#[cfg(test)]
mod tests {
    use logsy_model::{ByteOffset, FileGeneration, SourceId};

    use super::*;

    fn listed(line: u64, stale: bool, unverified: bool) -> ListedBookmark<'static> {
        let bookmark = Bookmark {
            source: SourceId::from_raw(1),
            generation: FileGeneration::from_raw(1),
            line,
            offset: ByteOffset::new(line * 10),
        };
        ListedBookmark {
            marked: Marked::Line(bookmark),
            bookmark,
            stale,
            unverified,
            annotation: None,
        }
    }

    #[test]
    fn stale_unverified_and_unreadable_bookmarks_are_left_out_and_counted() {
        // A stale one of the open generation: its bytes were others when it
        // was restored.
        let all = [
            listed(1, false, false),
            listed(2, true, false),
            listed(3, false, true),
            listed(4, false, false),
            listed(5, false, false),
        ];
        let (current, left_out) = current_bookmarks(&all, |at| at.line != 4);
        assert_eq!(current, [all[0].marked, all[4].marked]);
        assert_eq!(left_out, 3);
    }

    #[test]
    fn nothing_listed_is_nothing_left_out() {
        assert_eq!(current_bookmarks(&[], |_| true), (Vec::new(), 0));
    }
}
