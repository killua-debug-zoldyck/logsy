use logsy_model::EventRef;

use crate::{Bookmark, LinePosition};

/// What a bookmark marks. A line and the event that starts on it can both be
/// marked.
///
/// Ordered by kind first; [`Bookmarks::iter`](crate::Bookmarks::iter) lists
/// them by place instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Marked {
    /// A physical line.
    Line(Bookmark),
    /// A logical event, with all its lines.
    Event(EventRef),
}

impl Marked {
    /// The line it is on, or starts on.
    pub fn position(self) -> Bookmark {
        match self {
            Self::Line(position) => position,
            Self::Event(event) => event.into(),
        }
    }
}

impl From<LinePosition> for Marked {
    fn from(position: LinePosition) -> Self {
        Self::Line(position)
    }
}

impl From<EventRef> for Marked {
    fn from(event: EventRef) -> Self {
        Self::Event(event)
    }
}
