use super::Action;

/// What decides whether a command can run now. The window fills it in when a
/// menu is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommandState {
    /// How many tabs are open.
    pub tabs: usize,
    /// Whether the tab shown is a log.
    pub log_shown: bool,
    /// Whether the tab shown is the timeline.
    pub timeline_shown: bool,
    /// Whether the Events chart is shown above the log.
    pub events_shown: bool,
    /// Whether any source is open.
    pub has_sources: bool,
    /// Whether text is selected in the log that is shown.
    pub text_selected: bool,
    /// Whether a closed tab can be brought back.
    pub can_reopen: bool,
    /// Whether any bookmark is set.
    pub has_bookmarks: bool,
    /// Whether the workspace file is being read or written, or a choice about
    /// it is waiting for the user.
    pub workspace_busy: bool,
}

/// Why `action` cannot run in `state`, in a sentence for the user, or `None`
/// if it can.
pub fn unavailable(action: Action, state: &CommandState) -> Option<&'static str> {
    use Action::*;
    let need = |can: bool, why: &'static str| (!can).then_some(why);
    match action {
        EnterPath | OpenFolder | Exit | Bookmarks | RecentFiles | Highlights | ReaderSettings
        | KeyboardShortcuts | UserGuide => None,
        OpenWorkspace | SaveAs | SaveWorkspace => need(
            !state.workspace_busy,
            "Finish with the workspace file first.",
        ),
        GoTo | Find | NextMatch | PreviousMatch | ToggleBookmark | NextBookmark
        | PreviousBookmark => need(state.log_shown, "Show a log first."),
        Copy => need(state.log_shown, "Show a log first.")
            .or_else(|| need(state.text_selected, "Select text in the log first.")),
        ExportEvidence => need(state.has_bookmarks, "Set a bookmark first."),
        CloseTab => need(state.tabs > 0, "No tab is open."),
        NextTab | PreviousTab => need(state.tabs > 1, "Only one tab is open, or none."),
        ReopenTab => need(state.can_reopen, "No closed tab can be brought back."),
        Timeline | Events | Metrics | SourceReading | SourcesSidebar => {
            need(state.has_sources, "Open a file first.")
        }
        Moment => need(state.timeline_shown, "Show the timeline first."),
        HideEvents => need(state.events_shown, "The Events chart is not shown."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Action; 32] = [
        Action::OpenWorkspace,
        Action::SaveAs,
        Action::SaveWorkspace,
        Action::EnterPath,
        Action::OpenFolder,
        Action::Exit,
        Action::Copy,
        Action::GoTo,
        Action::Find,
        Action::NextMatch,
        Action::PreviousMatch,
        Action::ToggleBookmark,
        Action::NextBookmark,
        Action::PreviousBookmark,
        Action::Bookmarks,
        Action::ExportEvidence,
        Action::RecentFiles,
        Action::CloseTab,
        Action::ReopenTab,
        Action::Timeline,
        Action::Moment,
        Action::Events,
        Action::HideEvents,
        Action::Metrics,
        Action::SourceReading,
        Action::SourcesSidebar,
        Action::NextTab,
        Action::PreviousTab,
        Action::Highlights,
        Action::ReaderSettings,
        Action::KeyboardShortcuts,
        Action::UserGuide,
    ];

    /// What a case takes away from a state where everything can run.
    type Change = fn(&mut CommandState);

    fn ready() -> CommandState {
        CommandState {
            tabs: 2,
            log_shown: true,
            timeline_shown: true,
            events_shown: true,
            has_sources: true,
            text_selected: true,
            can_reopen: true,
            has_bookmarks: true,
            workspace_busy: false,
        }
    }

    #[test]
    fn everything_can_run_when_all_it_needs_is_there() {
        for action in ALL {
            assert_eq!(unavailable(action, &ready()), None, "{action:?}");
        }
    }

    #[test]
    fn opening_and_settings_can_run_with_nothing_open() {
        let nothing = CommandState::default();
        let can: Vec<Action> = ALL
            .into_iter()
            .filter(|action| unavailable(*action, &nothing).is_none())
            .collect();
        use Action::*;
        let expected = [
            OpenWorkspace,
            SaveAs,
            SaveWorkspace,
            EnterPath,
            OpenFolder,
            Exit,
            Bookmarks,
            RecentFiles,
            Highlights,
            ReaderSettings,
            KeyboardShortcuts,
            UserGuide,
        ];
        assert_eq!(can, expected);
    }

    #[test]
    fn each_need_is_told_when_it_is_missing() {
        let cases: [(Change, Action, &str); 13] = [
            (|s| s.log_shown = false, Action::Find, "Show a log first."),
            (
                |s| s.log_shown = false,
                Action::ToggleBookmark,
                "Show a log first.",
            ),
            (
                |s| s.text_selected = false,
                Action::Copy,
                "Select text in the log first.",
            ),
            (
                |s| s.has_bookmarks = false,
                Action::ExportEvidence,
                "Set a bookmark first.",
            ),
            (|s| s.tabs = 0, Action::CloseTab, "No tab is open."),
            (
                |s| s.tabs = 1,
                Action::NextTab,
                "Only one tab is open, or none.",
            ),
            (
                |s| s.can_reopen = false,
                Action::ReopenTab,
                "No closed tab can be brought back.",
            ),
            (
                |s| s.has_sources = false,
                Action::Events,
                "Open a file first.",
            ),
            (
                |s| s.has_sources = false,
                Action::SourceReading,
                "Open a file first.",
            ),
            (
                |s| s.has_sources = false,
                Action::SourcesSidebar,
                "Open a file first.",
            ),
            (
                |s| s.events_shown = false,
                Action::HideEvents,
                "The Events chart is not shown.",
            ),
            (
                |s| s.timeline_shown = false,
                Action::Moment,
                "Show the timeline first.",
            ),
            (
                |s| s.workspace_busy = true,
                Action::SaveWorkspace,
                "Finish with the workspace file first.",
            ),
        ];
        for (change, action, why) in cases {
            let mut state = ready();
            change(&mut state);
            assert_eq!(unavailable(action, &state), Some(why), "{action:?}");
        }
    }

    #[test]
    fn copy_without_a_log_says_to_show_one() {
        let state = CommandState {
            log_shown: false,
            text_selected: false,
            ..ready()
        };
        assert_eq!(unavailable(Action::Copy, &state), Some("Show a log first."));
    }
}
