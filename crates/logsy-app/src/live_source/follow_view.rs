use logsy_index::LineIndex;
use logsy_io::{MonitorReport, ResetReason, SourceStatus};
use logsy_model::{FileGeneration, SourceId};
use logsy_workspace::{SavedPause, SavedPosition, SavedSourceView};

use crate::{FollowViewError, LinePosition};

/// Where a paused view stays: a line of the source, never a pixel or a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollAnchor {
    /// The line the user was looking at, exactly as it was given.
    pub position: LinePosition,
    /// Why the position no longer exists, if the file was rotated, truncated
    /// or replaced since. It must then not be used in the current file.
    pub stale: Option<ResetReason>,
}

/// The newest line that was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LatestLine {
    /// The line.
    pub position: LinePosition,
    /// Whether it has no terminator yet, so the writer may still extend it.
    pub partial: bool,
}

/// Whether what a live view shows is up to date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    /// The source can be read and its path names it.
    Live,
    /// The path names no file. The view shows the last one until a file
    /// appears at the path.
    Missing,
    /// Reading fails: the source is being retried or was given up. The view
    /// shows what was read before.
    Unreachable(SourceStatus),
}

/// Whether the view of one growing source follows its newest line or is
/// paused, and what it shows in either case.
///
/// - **Following:** the view shows [`latest`](Self::latest), which moves with
///   every append. A line counts from its first byte, so a line without its
///   terminator is the latest one, marked as partial.
/// - **Paused:** the [`anchor`](Self::anchor) stays where it is. Appended
///   lines change only [`new_lines`](Self::new_lines); the rest of a line
///   that had begun before the pause is not a new line.
/// - **A new file generation** while paused leaves the anchor in place,
///   marked stale with the reason. The count starts again, because every line
///   of the new file is new and the old file's are gone from the source.
/// - **An unreachable or missing source** changes neither the mode, the
///   anchor nor the latest line; [`availability`](Self::availability) says so.
///
/// It holds positions and counts, never log text, and reads nothing.
#[derive(Clone, Copy, Debug)]
pub struct FollowView {
    source: SourceId,
    generation: FileGeneration,
    latest: Option<LatestLine>,
    line_count: u64,
    paused: Option<Pause>,
    status: SourceStatus,
    missing: bool,
}

#[derive(Clone, Copy, Debug)]
struct Pause {
    anchor: Option<ScrollAnchor>,
    /// Lines that were already there: the rest are new.
    lines_before: u64,
}

impl FollowView {
    /// A view that follows `source`, opened at `generation`.
    pub(crate) fn new(source: SourceId, generation: FileGeneration) -> Self {
        Self {
            source,
            generation,
            latest: None,
            line_count: 0,
            paused: None,
            status: SourceStatus::Connected,
            missing: false,
        }
    }

    /// The view of a saved tab, in `source` at `generation`. `changed` says
    /// why the file is not the one that was saved, if it is not: the anchor is
    /// stale then, and every line is new.
    pub(crate) fn restored(
        source: SourceId,
        generation: FileGeneration,
        saved: &SavedSourceView,
        changed: Option<ResetReason>,
    ) -> Self {
        let paused = saved.paused.map(|pause| Pause {
            anchor: pause.anchor.map(|anchor| ScrollAnchor {
                position: LinePosition {
                    source,
                    generation: anchor.generation,
                    line: anchor.line,
                    offset: anchor.offset,
                },
                // Whatever the file says, a place in another generation is
                // not a place in this one.
                stale: pause
                    .stale
                    .or(changed)
                    .or((anchor.generation != generation).then_some(ResetReason::Reopened)),
            }),
            lines_before: match changed {
                Some(_) => 0,
                None => pause.lines_before,
            },
        });
        Self {
            paused,
            ..Self::new(source, generation)
        }
    }

    /// Where the view is paused, for a workspace.
    pub(crate) fn saved_pause(&self) -> Option<SavedPause> {
        self.paused.map(|pause| SavedPause {
            anchor: pause.anchor.map(|anchor| SavedPosition {
                generation: anchor.position.generation,
                line: anchor.position.line,
                offset: anchor.position.offset,
            }),
            stale: pause.anchor.and_then(|anchor| anchor.stale),
            lines_before: pause.lines_before,
        })
    }

    /// Stops following and stays at `anchor`, the line the user is looking
    /// at; `None` for a source without lines. Pausing a paused view moves its
    /// anchor, as scrolling does, and keeps the count of new lines.
    ///
    /// # Errors
    ///
    /// Returns a [`FollowViewError`] if the line is of another source or of
    /// another generation than the current one.
    pub fn pause_at(&mut self, anchor: Option<LinePosition>) -> Result<(), FollowViewError> {
        if let Some(position) = anchor {
            if position.source != self.source {
                return Err(FollowViewError::OtherSource {
                    given: position.source,
                    expected: self.source,
                });
            }
            if position.generation != self.generation {
                return Err(FollowViewError::StaleGeneration {
                    given: position.generation,
                    current: self.generation,
                });
            }
        }
        self.paused = Some(Pause {
            anchor: anchor.map(|position| ScrollAnchor {
                position,
                stale: None,
            }),
            lines_before: self
                .paused
                .map_or(self.line_count, |pause| pause.lines_before),
        });
        Ok(())
    }

    /// Follows again and returns the newest line to go to; `None` while the
    /// current file has no lines. The anchor is forgotten.
    pub fn resume(&mut self) -> Option<LatestLine> {
        self.paused = None;
        self.latest
    }

    /// Takes over what a monitor tick reported about this source; reports
    /// about other sources are ignored. Call it after the tick's events were
    /// applied.
    pub fn record(&mut self, report: &MonitorReport) {
        if report.source != self.source {
            return;
        }
        self.status = report.status;
        // A missing path is passed on as an event, so a reconcile without
        // events found the file and nothing new in it.
        if matches!(&report.result, Ok(outcome) if outcome.events == 0) {
            self.missing = false;
        }
    }

    /// The source's current file generation.
    pub fn generation(&self) -> FileGeneration {
        self.generation
    }

    /// Whether the view follows the newest line.
    pub fn is_following(&self) -> bool {
        self.paused.is_none()
    }

    /// Where the view is paused; `None` while it follows, or if there was no
    /// line to stay at.
    pub fn anchor(&self) -> Option<ScrollAnchor> {
        self.paused?.anchor
    }

    /// Lines that began since the view was paused, in the current file
    /// generation; 0 while it follows.
    pub fn new_lines(&self) -> u64 {
        self.paused.map_or(0, |pause| {
            self.line_count.saturating_sub(pause.lines_before)
        })
    }

    /// The newest line read of the current file generation.
    pub fn latest(&self) -> Option<LatestLine> {
        self.latest
    }

    /// Whether the source can be read now.
    pub fn availability(&self) -> Availability {
        match self.status {
            SourceStatus::Connected if self.missing => Availability::Missing,
            SourceStatus::Connected => Availability::Live,
            status => Availability::Unreachable(status),
        }
    }

    /// Takes over what `source` says about the same source, which a thread
    /// keeps up to date, and keeps its own place. `reset` says why the
    /// source's generation began; if this view is on an older one, its place
    /// becomes stale.
    pub fn catch_up(&mut self, source: &Self, reset: Option<ResetReason>) {
        if source.source != self.source {
            return;
        }
        if source.generation != self.generation {
            self.reset(source.generation, reset.unwrap_or(ResetReason::Reopened));
        }
        self.latest = source.latest;
        self.line_count = source.line_count;
        self.status = source.status;
        self.missing = source.missing;
    }

    /// Takes over the newest line of the current generation's `index`.
    pub(crate) fn grew(&mut self, index: &LineIndex) {
        self.missing = false;
        self.line_count = index.line_count();
        self.latest = index.last_line().map(|(line, offset)| LatestLine {
            position: LinePosition {
                source: self.source,
                generation: self.generation,
                line,
                offset,
            },
            partial: index.has_partial_line(),
        });
    }

    /// Moves to `generation`, whose lines are not read yet.
    pub(crate) fn reset(&mut self, generation: FileGeneration, reason: ResetReason) {
        self.generation = generation;
        self.missing = false;
        self.latest = None;
        self.line_count = 0;
        if let Some(pause) = &mut self.paused {
            pause.lines_before = 0;
            if let Some(anchor) = &mut pause.anchor {
                anchor.stale.get_or_insert(reason);
            }
        }
    }

    /// Records whether the path names no file.
    pub(crate) fn set_missing(&mut self, missing: bool) {
        self.missing = missing;
    }
}
