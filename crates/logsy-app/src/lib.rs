//! Logsy desktop application.
//!
//! The window is in [`ui`], the only module that knows the UI toolkit.
//! The state behind it is in the others:
//!
//! - task orchestration: running expensive work on worker threads
//!   with bounded queues, cooperative cancellation, progress reports, partial
//!   results delivered with backpressure and request epochs that keep
//!   superseded results out of views. See [`Orchestrator`];
//! - what is open: the sources, their tabs, closing and reopening them, and
//!   saving and restoring all of it. See [`Session`];
//! - opening a folder's files as independent read-only sources. See
//!   [`open_folder`];
//! - bookmarks on physical lines and logical events with notes,
//!   flagged stale when their file rotates. See [`Bookmarks`];
//! - the rows that a view shows of a source of any size, and scrolling them.
//!   See [`RowView`] and [`read_rows`];
//! - going to a line or a byte offset, and selecting and copying text by
//!   source byte positions. See [`go_to_line`], [`Selection`] and
//!   [`copy_selection`];
//! - searching the file that is shown, going from match to match, and the text
//!   of the results. See [`Workbench::search`] and [`ActiveSearch`];
//! - following a growing source, pausing at a source position and resuming at
//!   the newest line. See [`LiveSource`];
//! - choosing how each source is read over time, and suggesting it. See
//!   [`ReadingChoice`] and [`Workbench::suggest_reading`];
//! - the unified timeline of the open sources and its screen:
//!   building and filtering it in tasks, the texts of its rows and going from
//!   a row to its line. See [`Workbench::open_timeline`] and
//!   [`ActiveTimeline`];
//! - the Events chart, drawn in [`ui`] above the log: counting the events of the
//!   chosen sources per time bucket, by severity and for a query, in a task,
//!   the numbers of a bucket or a stretch, and which buckets are in view and
//!   selected. See [`Workbench::show_frequency`], [`ActiveFrequency`] and
//!   [`ChartWindow`];
//! - the Metrics chart, drawn in [`ui`]: reading up to six metrics
//!   of the chosen sources into the same time buckets in a task, with the
//!   exact statistics, percentile estimates and drawn values of each bucket,
//!   and the sources a metric does not apply to. See
//!   [`Workbench::open_metrics`] and [`ActiveMetrics`];
//! - moving the other sources' views to the time of a timeline entry, with
//!   what each answers. See [`Workbench::show_moment`] and [`Moment`];
//! - previewing how a profile reads one source, from the start or the marked
//!   line. See [`Workbench::preview`] and [`ActivePreview`];
//! - the commands of the window, whichever menu item or keys run them, and
//!   why one cannot run now. See [`ui::Action`] and [`ui::COMMANDS`];
//! - finding the pages of the user guide that Help ▸ User guide opens,
//!   beside the program or in the repository it was built from;
//! - deciding when to draw a frame, and waking the UI at most once per frame.
//!   See [`FramePacer`] and [`UpdateSignal`];
//! - following Windows High Contrast while the window is open. See
//!   [`ContrastWatch`];
//! - deciding whether the driver's OpenGL can draw the window, and
//!   describing the driver in diagnostics. See
//!   [`check_opengl_version`] and [`RendererInfo`];
//! - the sources opened in this session, closed ones included, reopening
//!   them, and checking which recent files can be opened. See
//!   [`SessionHistory`], [`reopen_source`] and [`check_recent_files`];
//! - keeping the user's preferences and saving their changes to
//!   `settings.toml` by a task. See [`PreferenceStore`];
//! - taking sources, views and bookmarks into a workspace and back.
//!   [`Workbench::save_workspace_as`] creates a file and
//!   [`Workbench::save_workspace`] updates it. [`Workbench::open_workspace`]
//!   loads a preview. Only [`Workbench::confirm_workspace`] opens sources.
//!   See [`restore_source`], [`saved_source_view`],
//!   [`LiveSource::restored`] and [`restore_bookmarks`].
//!
//! This work lives here rather than in an engine crate because it calls every
//! engine (docs/how-it-works/architecture.html, ADR 0002).
//!
//! The design follows ADR 0002: standard library threads and bounded
//! `std::sync::mpsc::sync_channel`s, no async runtime, owned messages and no
//! detached threads.

mod applied_settings;
mod bookmarks;
mod chart;
mod chart_export;
mod chart_records;
mod command;
mod contrast_watch;
mod evidence;
mod folder_sources;
mod frame_pacing;
mod frequency;
mod freshness;
mod highlight_draft;
mod highlights;
mod history;
mod investigation;
mod line_start;
mod list_texts;
mod live_driver;
mod live_source;
mod metrics;
mod navigation;
mod orchestration;
mod preference_store;
mod preview;
mod profile_editing;
mod quiet_panics;
mod renderer_check;
mod row_marks;
mod rows;
mod search;
mod selection;
mod session;
mod source_reading;
mod text_query;
mod time_input;
mod timeline;
pub mod ui;
mod user_guide;
mod volume;
mod workbench;

pub use bookmarks::{
    Bookmark, BookmarkError, BookmarkLimit, Bookmarks, DEFAULT_MAX_BOOKMARKS, ListedBookmark,
    MAX_BOOKMARKS_CEILING, Marked, RestoredBookmark, Toggled, mark_digest,
};
pub use chart::{
    ChartSelection, ChartWindow, EventsBuckets, TimeTick, number_ticks, time_ticks, value_ticks,
};
pub use chart_export::{ChartExportStage, ChartExportStatus, ChartShot, ChartStamp, ExportedChart};
pub use chart_records::{ChartRecords, RecordsStage};
pub use contrast_watch::{CONTRAST_CHECK_INTERVAL, ContrastWatch};
pub use evidence::{
    DraftRedaction, EvidenceChoice, EvidenceExportStatus, EvidencePick, EvidenceStage,
    MAX_PREVIEWED_SPANS, PreviewedSpan, RedactionDraft, RedactionPreview, RedactionStage,
    SHOWN_SPAN_BYTES,
};
pub use folder_sources::{
    FolderOutcome, FolderSources, OpenedSource, SkipCause, SkippedSource, open_folder,
};
pub use frame_pacing::{
    DEFAULT_REFRESH_RATE_MILLIHERTZ, FrameAction, FramePacer, InvalidRefreshRate,
    MAX_REFRESH_RATE_MILLIHERTZ, MIN_REFRESH_RATE_MILLIHERTZ, RefreshRate, UpdateSignal,
};
pub use frequency::{
    ActiveFrequency, BucketValues, FrequencyChoice, FrequencyShape, FrequencyStage, TOP_VALUES,
    TopOccurrences,
};
pub use freshness::Freshness;
pub(crate) use freshness::SourceRead;
pub use highlight_draft::{DraftRule, HighlightDraft};
pub use highlights::Highlights;
pub use history::{
    CheckOutcome, DEFAULT_MAX_HISTORY_ENTRIES, HistoryEntry, HistoryError, HistoryLimit,
    MAX_HISTORY_ENTRIES_CEILING, RecentCheck, RecentFileStatus, RecentList, RecentRow,
    ReopenOutcome, ReopenedSource, SessionHistory, SourceState, check_recent_files, reopen_source,
};
pub use investigation::{
    restore_bookmarks, restore_source, restored_selection, saved_bookmarks, saved_source_view,
};
pub use line_start::LineStart;
pub use live_driver::{
    COMMAND_QUEUE_CAPACITY, LiveDriver, LiveDriverStopped, MAX_WATCHED_FOLDERS, SourceNow,
};
pub use live_source::{
    Availability, FollowView, FollowViewError, LatestLine, LiveSource, LiveSourceError,
    ScrollAnchor,
};
pub use metrics::{
    ActiveMetrics, ChartedSeries, MAX_SERIES, MetricInput, MetricLine, MetricsShape, MetricsStage,
    SeriesDistribution, SeriesProblem,
};
pub use navigation::{
    IndexedSource, LinePosition, LineTarget, OffsetTarget, go_to_line, go_to_offset,
};
pub use orchestration::{
    DEFAULT_TASK_QUEUE_CAPACITY, DEFAULT_UPDATE_QUEUE_CAPACITY, DEFAULT_WORKERS,
    MAX_TASK_QUEUE_CAPACITY, MAX_UPDATE_QUEUE_CAPACITY, MAX_WORKERS, Orchestrator,
    OrchestratorConfig, OrchestratorError, Progress, RequestEpoch, TaskContext, TaskOutcome,
    TaskUpdate, UpdateKind, ViewId,
};
pub use preference_store::PreferenceStore;
pub use preview::{
    ActivePreview, InvalidTexts, PreviewFrom, PreviewReport, PreviewStage, ProfileFault,
};
pub use profile_editing::{ProfileFileStage, ProfileFileStatus};
pub use quiet_panics::install_quiet_panic_hook;
pub use renderer_check::{
    MIN_OPENGL_VERSION, OpenGlVersion, RendererInfo, RendererProblem, check_opengl_version,
};
pub use rows::{
    DEFAULT_ROW_CACHE_BYTES, DEFAULT_ROW_CACHE_ROWS, DEFAULT_ROW_TEXT_BYTES, DisplayKind,
    DisplayRun, DisplayText, JumpTo, MAX_ROW_CACHE_BYTES, MAX_ROW_CACHE_ROWS, MAX_ROW_TEXT_BYTES,
    Row, RowAnswer, RowEnd, RowLimits, RowLimitsError, RowRequest, RowSlot, RowTarget, RowTop,
    RowView, TAB_COLUMNS, read_rows,
};
pub use search::{
    ActiveSearch, DEFAULT_RESULT_TEXT_BYTES, InvalidResultTextLimit, MAX_RESULT_TEXT_BYTES,
    MIN_RESULT_TEXT_BYTES, ResultText, ResultTextLimit, SearchInput, SearchLimits, SearchStage,
    SearchTotals, Step, StepNotice,
};
pub use selection::{
    CaretMove, CopiedText, CopyLimit, CopyOutcome, DEFAULT_MAX_COPY_BYTES, MAX_COPY_BYTES_CEILING,
    Selection, SelectionError, copy_selection, moved_caret, select_lines, word_at,
};
pub use session::{
    DEFAULT_MAX_TABS, FolderReport, MAX_TABS_CEILING, MetricsTab, OpenFile, Session, SessionConfig,
    SessionError, SessionSnapshot, SessionSource, SourceStage, SourceTab, Tab, TabContent, TabId,
    TabLimit, TabPlace, TimelineTab,
};
pub use source_reading::{
    FailedSource, LeftOutReason, LeftOutSource, MAX_YOUR_PROFILES, ProfileCount, ReadingChoice,
    ReadingChoiceError, ReadingLabel, ReadingProblem, ReadingSuggestion, YourProfile, YourProfiles,
};
pub(crate) use time_input::time_range_input;
pub use time_input::{TimeInputError, parse_time_range};
pub use timeline::{
    ActiveTimeline, Moment, MomentAnswer, MomentOutcome, Side, TextChange, TimelineFilterChange,
    TimelineStage,
};
pub use workbench::{
    BookmarkNotice, Copied, GoTo, JumpNotice, OpenView, Suggested, Workbench, WorkbenchConfig,
};
