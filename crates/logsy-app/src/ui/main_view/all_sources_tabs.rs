//! The tabs over all sources, the timeline and the Metrics chart, and the
//! Events chart above the log: showing them, asking how sources are read,
//! and reading again once that changed.

use super::MainView;
use crate::{FrequencyStage, MetricsStage, SessionError, TabContent, TimelineStage};

impl MainView {
    pub(super) fn is_timeline_shown(&self) -> bool {
        let session = self.workbench.session();
        let tab = session.active().and_then(|tab| session.tab(tab));
        tab.is_some_and(|tab| matches!(tab.content(), TabContent::Timeline(_)))
    }

    pub(super) fn is_metrics_shown(&self) -> bool {
        let session = self.workbench.session();
        let tab = session.active().and_then(|tab| session.tab(tab));
        tab.is_some_and(|tab| matches!(tab.content(), TabContent::Metrics(_)))
    }

    /// Shows the timeline tab, and asks how the sources are read if the user
    /// has not said it of any.
    pub(super) fn show_timeline(&mut self) {
        let opened = self.workbench.open_timeline().map(|_| ());
        self.ask_how_sources_are_read(opened);
    }

    /// Shows the Events chart above the log and gives it the keyboard, and
    /// asks how the sources are read if the user has not said it of any.
    pub(super) fn show_events(&mut self) {
        self.workbench.show_frequency();
        self.events.focus();
        self.ask_how_sources_are_read(Ok(()));
    }

    /// Shows the Metrics tab, and asks how the sources are read if the user
    /// has not said it of any.
    pub(super) fn show_metrics(&mut self) {
        let opened = self.workbench.open_metrics().map(|_| ());
        self.ask_how_sources_are_read(opened);
    }

    fn ask_how_sources_are_read(&mut self, opened: Result<(), SessionError>) {
        if let Err(error) = opened {
            self.notices.add(error.to_string());
            return;
        }
        let sources = self.workbench.session().sources();
        if sources.iter().all(|one| one.reading().profile.is_none()) {
            self.reading.open(&self.workbench);
        }
    }

    /// Moves the other logs to the time of the marked event, if the timeline
    /// is shown, and lists what each answers.
    pub(super) fn show_moment(&mut self) {
        if !self.is_timeline_shown() {
            return;
        }
        let stage = self.workbench.timeline().map(|timeline| timeline.stage());
        let marked = self.timeline.marked(&self.workbench);
        match marked {
            _ if stage == Some(&TimelineStage::Building) => {
                self.said = Some("The timeline is being built.");
            }
            Some(row) => {
                self.workbench.show_moment(row);
                self.lists.show_moment();
            }
            None => self.said = Some("Mark an event of the timeline first."),
        }
    }

    /// Builds the timeline, counts the events and reads the metrics again
    /// after the user said how sources are read. What was never built or counted starts by
    /// itself.
    pub(super) fn read_again(&mut self, changed: bool) {
        let stage = self.workbench.timeline().map(|timeline| timeline.stage());
        let again = stage.is_some_and(|stage| {
            stage != &TimelineStage::Waiting && (changed || stage != &TimelineStage::Built)
        });
        if again {
            self.workbench.build_timeline_now();
        }
        let stage = self.workbench.frequency().map(|events| events.stage());
        let again = stage.is_some_and(|stage| {
            stage != &FrequencyStage::Waiting && (changed || stage != &FrequencyStage::Counted)
        });
        if again {
            self.workbench.count_now();
        }
        let stage = self.workbench.metrics().map(|metrics| metrics.stage());
        let again = stage.is_some_and(|stage| {
            stage != &MetricsStage::Waiting && (changed || stage != &MetricsStage::Read)
        });
        if again {
            self.workbench.chart_metrics_now();
        }
    }
}
