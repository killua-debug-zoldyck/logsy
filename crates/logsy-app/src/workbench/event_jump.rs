//! Going from an event of the timeline, of a chart's records or of a
//! stretch of the Events chart to its line in a tab of its source, and why
//! that is not done.

use std::fmt;

use logsy_model::EventRef;
use logsy_parser::StaleEntry;

use crate::{SessionSource, Tab, TabId, Workbench};

/// Why the line of an event is not gone to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JumpNotice {
    /// The file of a timeline entry was rotated, truncated or replaced.
    Stale(StaleEntry),
    /// The file of a chart's record was rotated, truncated or replaced.
    ChartStale,
    /// Its source was closed.
    Closed,
    /// Its source is not open.
    NotOpen,
    /// "Go to" was asked while no tab of a file was shown.
    NoFileShown,
    /// The file of the shown tab is not in the Events chart, or the chart
    /// has no counts.
    NotCounted,
    /// The file of the shown tab has no event in the chosen stretch.
    NoEventThere,
    /// The file could not be read, in words.
    Unreadable(String),
}

impl fmt::Display for JumpNotice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stale(stale) => stale.fmt(formatter),
            Self::ChartStale => formatter.write_str(
                "the file of this record was rotated, truncated or replaced since the chart was \
                 made; make the chart again",
            ),
            Self::Closed => formatter.write_str("the source of this event was closed"),
            Self::NotOpen => formatter.write_str("the source of this event is not open"),
            Self::NoFileShown => formatter.write_str("show the tab of a file to go to its events"),
            Self::NotCounted => formatter.write_str("the file that is shown is not in the chart"),
            Self::NoEventThere => {
                formatter.write_str("the file that is shown has no event in the chosen buckets")
            }
            Self::Unreadable(why) => write!(formatter, "the file cannot be read: {why}"),
        }
    }
}

/// Where the event that is gone to comes from, which says what to do when
/// its file is not the one it was read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum JumpFrom {
    Timeline,
    Chart,
}

impl JumpFrom {
    fn stale(self, stale: StaleEntry) -> JumpNotice {
        match self {
            Self::Timeline => JumpNotice::Stale(stale),
            Self::Chart => JumpNotice::ChartStale,
        }
    }
}

/// A line to go to once its tab is shown, and why the last one was not.
#[derive(Debug, Default)]
pub(super) struct Jumping {
    pub(super) going_to: Option<(TabId, EventRef, JumpFrom)>,
    pub(super) notice: Option<JumpNotice>,
}

impl Workbench {
    /// Goes to the line of `event` in a tab of its source, unless its file
    /// is not the one it was read from.
    pub(super) fn go_to_event(&mut self, event: EventRef, from: JumpFrom) {
        self.go_to_event_in(event, from, None);
    }

    /// The same, in tab `shown` if it shows the source, else in its first
    /// tab.
    pub(super) fn go_to_event_in(&mut self, event: EventRef, from: JumpFrom, shown: Option<TabId>) {
        let source = event.provenance().source();
        let given = event.provenance().generation();
        let checked = match self.session.source(source).map(SessionSource::file) {
            None => Err(JumpNotice::Closed),
            Some(None) => Err(JumpNotice::NotOpen),
            Some(Some(file)) if file.generation == given => Ok(()),
            Some(Some(file)) => Err(from.stale(StaleEntry {
                given,
                current: file.generation,
            })),
        };
        let mut tabs = self.session.tabs().iter();
        let in_shown = shown.filter(|tab| {
            let tab = self.session.tab(*tab);
            tab.is_some_and(|tab| tab.source() == Some(source))
        });
        let tab = in_shown.or_else(|| tabs.find(|tab| tab.source() == Some(source)).map(Tab::id));
        match (checked, tab) {
            (Ok(()), Some(tab)) => {
                self.session.activate(tab);
                self.jumping.notice = None;
                self.jumping.going_to = Some((tab, event, from));
                self.go_to_waiting_event();
            }
            (Err(notice), _) => self.jumping.notice = Some(notice),
            // Every source has a tab.
            (Ok(()), None) => {}
        }
        self.signal.updated();
    }

    /// Goes to the line that waits for its tab, if that is shown now.
    pub(super) fn go_to_waiting_event(&mut self) {
        let Some((tab, event, from)) = self.jumping.going_to else {
            return;
        };
        if self.session.active() != Some(tab) {
            self.jumping.going_to = None;
            return;
        }
        // Its rows come later.
        let Some(mut view) = self.view().filter(|view| view.tab == tab) else {
            return;
        };
        let generation = view.rows.generation();
        let given = event.provenance().generation();
        let notice = if generation == given {
            let start = event.span().start();
            view.reveal(start, start, start);
            None
        } else {
            Some(from.stale(StaleEntry {
                given,
                current: generation,
            }))
        };
        self.jumping.going_to = None;
        self.jumping.notice = notice;
    }

    /// Why the last event of the timeline or of a chart's records was not
    /// gone to, once.
    pub fn take_jump_notice(&mut self) -> Option<JumpNotice> {
        self.jumping.notice.take()
    }
}
