//! The rows of the timeline: the texts of those in view, the time at the top
//! and going from a row to its line.

use std::ops::Range;
use std::sync::Arc;

use super::event_jump::JumpFrom;
use super::timelining::{TEXTS, TimelineAnswer};
use crate::timeline::{RowSource, read_texts};
use crate::{ActiveTimeline, TaskOutcome, Workbench};

/// Reading and following the rows of the timeline.
impl Workbench {
    /// Reads the text of the rows `shown`, in a task, as far as it is not
    /// there yet. [`ActiveTimeline::text`] has it later. Call it in every
    /// frame with what the list shows.
    pub fn read_timeline(&mut self, shown: Range<usize>) {
        let Some(current) = &self.timelining.current else {
            return;
        };
        let Some(timeline) = current.timeline() else {
            return;
        };
        let rows = shown.start..shown.end.min(timeline.len());
        let readable: Vec<usize> = rows.filter(|row| self.row_source(*row).is_some()).collect();
        let Some(current) = &mut self.timelining.current else {
            return;
        };
        let Some(wanted) = current.texts.want(&readable, &[]) else {
            return;
        };
        let wanted: Vec<_> = wanted
            .into_iter()
            .filter_map(|row| self.row_source(row))
            .collect();
        let limit = self.config.search.text;
        let submitted = self.timelining.tasks.submit(TEXTS, move |context| {
            match read_texts(&wanted, limit, context.cancellation_token()) {
                Some(texts) => TaskOutcome::Completed(TimelineAnswer::Texts(texts)),
                None => TaskOutcome::Cancelled,
            }
        });
        if submitted.is_err() {
            // Ask again in the next frame.
            if let Some(current) = &mut self.timelining.current {
                current.texts.take(Vec::new());
            }
            self.signal.updated();
        }
    }

    /// What it takes to read the text of a row, if the file that the row is
    /// of is still the one that is open.
    fn row_source(&self, row: usize) -> Option<RowSource> {
        let entry = self.timeline()?.timeline()?.entry(row)?;
        let source = entry.event().provenance().source();
        let file = self.session.source(source)?.file()?;
        let event = entry.event_in(file.generation).ok()?;
        Some(RowSource {
            row,
            reader: Arc::clone(&file.reader),
            encoding: file.encoding,
            span: event.span(),
        })
    }

    /// Keeps the time of row `index`, which is at the top of the list, in the
    /// timeline tab.
    pub fn set_timeline_at(&mut self, index: usize) {
        let Some(current) = &self.timelining.current else {
            return;
        };
        let Some(timeline) = current.timeline() else {
            return;
        };
        if index >= timeline.len() {
            return;
        }
        // An untimed row stands behind the one before it.
        let at = (0..=index)
            .rev()
            .find_map(|row| timeline.entry(row)?.timestamp());
        let tab = current.tab;
        if let Some(filter) = self.session.timeline_tab_mut(tab) {
            filter.at = at;
        }
    }

    /// Goes to the line of row `index` in a tab of its source.
    /// [`take_jump_notice`](Self::take_jump_notice) says why if that cannot
    /// be done.
    pub fn go_to_entry(&mut self, index: usize) {
        let entry = self.timeline().and_then(ActiveTimeline::timeline);
        if let Some(entry) = entry.and_then(|timeline| timeline.entry(index).copied()) {
            self.go_to_event(entry.event(), JumpFrom::Timeline);
        }
    }
}
