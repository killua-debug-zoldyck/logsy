use crate::BookmarkNotice;

/// What is said about bookmarks.
pub(super) enum BookmarkMessage {
    /// Until the user does something else.
    Short(&'static str),
    /// Until the user closes it, because it says what to do.
    Lasting(String),
}

/// What to say for `notice`.
pub(super) fn bookmark_message(notice: BookmarkNotice) -> BookmarkMessage {
    BookmarkMessage::Short(match notice {
        BookmarkNotice::WentOnFromStart => "No further bookmark: this is the first one",
        BookmarkNotice::WentOnFromEnd => "No earlier bookmark: this is the last one",
        BookmarkNotice::NoneInFile => "This file has no bookmark to go to",
        BookmarkNotice::NoLineMarked => "Mark a line first: click it, or press Ctrl + Down",
        BookmarkNotice::NumberUnknown => {
            "The number of this line is not known yet, and a bookmark needs it"
        }
        BookmarkNotice::Stale => "This bookmark is stale: nothing goes there",
        BookmarkNotice::Unverified => "This bookmark was not checked: nothing goes there",
        BookmarkNotice::Refused(reason) => {
            return BookmarkMessage::Lasting(format!("No bookmark was changed: {reason}"));
        }
    })
}
