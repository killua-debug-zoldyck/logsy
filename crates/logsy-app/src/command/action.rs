/// A command of the window. A menu item and a key that do the same give the
/// same action, which is acted on in one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Review a saved investigation.
    OpenWorkspace,
    /// Create a new workspace.
    SaveAs,
    /// Update the current workspace.
    SaveWorkspace,
    /// Open the dialog for the path of a file or folder to open.
    EnterPath,
    /// Open the dialog that opens a folder with options.
    OpenFolder,
    /// Close the window, as its close button does.
    Exit,
    /// Copy the text selected in the log.
    Copy,
    /// Open the dialog that goes to a line or a byte offset.
    GoTo,
    /// Give the search field the keyboard.
    Find,
    /// Go to the next match.
    NextMatch,
    /// Go to the match before.
    PreviousMatch,
    /// Set or remove the bookmark of the marked line.
    ToggleBookmark,
    /// Go to the next bookmark of the file.
    NextBookmark,
    /// Go to the bookmark before.
    PreviousBookmark,
    /// Show the list of bookmarks and give it the keyboard.
    Bookmarks,
    /// Open the dialog that exports bookmarks as evidence.
    ExportEvidence,
    /// Show the list of recent files and give it the keyboard.
    RecentFiles,
    /// Close the tab that is shown.
    CloseTab,
    /// Bring back the tab closed last.
    ReopenTab,
    /// Show the timeline of the open sources.
    Timeline,
    /// Move the other logs to the time of the marked event of the timeline.
    Moment,
    /// Show the Events chart above the log and give it the keyboard.
    Events,
    /// Hide the Events chart.
    HideEvents,
    /// Show the Metrics chart of the open sources.
    Metrics,
    /// Open the dialog that says how each source is read over time.
    SourceReading,
    /// Open the sources sidebar if it is closed, and close it if it is open.
    SourcesSidebar,
    /// Show the tab to the right.
    NextTab,
    /// Show the tab to the left.
    PreviousTab,
    /// Open the dialog of the highlight rules, which apply to all logs.
    Highlights,
    /// Open the dialog with the log font, its size, the line spacing and
    /// wrapping, which apply to all logs.
    ReaderSettings,
    /// Show the list of the keys of the window.
    KeyboardShortcuts,
    /// Open the user guide in the default browser.
    UserGuide,
}
