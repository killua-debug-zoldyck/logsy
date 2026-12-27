use super::asking::{Copied, Found};
use logsy_workspace::HighlightRules;

use crate::{RowAnswer, RowRequest, TabId, ViewId};

/// What a task of the workbench found.
pub(super) enum TaskAnswer {
    Workspace(Box<super::workspace::Answer>),
    /// Rows that came before the answer was complete.
    SomeRows(RowAnswer),
    /// The task for a request ended: with its rows, without them because it
    /// was cancelled, or with an error.
    Rows(RowRequest, Result<Option<RowAnswer>, String>),
    /// A copy ended.
    Copied(Copied),
    /// Where to go, or why nowhere.
    WentTo(Result<Found, String>),
    /// Highlight rules checked, or why they cannot be used; with the number
    /// of the request.
    Highlights(u64, Result<HighlightRules, String>),
}

/// What a request is for. Each has at most one task at a time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TaskFor {
    /// A workspace read or save.
    Workspace,
    /// The text for the clipboard.
    Copy,
    /// A place to go to.
    GoTo,
    /// Highlight rules to check.
    Highlights,
    Rows(TabId),
}

impl TaskFor {
    pub(super) fn view(self) -> ViewId {
        ViewId::from_raw(match self {
            // Tabs count up from 1.
            Self::Workspace => u64::MAX - 1,
            Self::Copy => 0,
            Self::GoTo => u64::MAX,
            Self::Highlights => u64::MAX - 2,
            Self::Rows(tab) => tab.get(),
        })
    }
}
