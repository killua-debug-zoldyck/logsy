//! Showing one moment of the timeline in the other sources: what
//! each of them answers, and moving the views of those that have an event.
//! Nothing is read; it is all in memory.

use std::cmp::Ordering;

use logsy_model::{EventRef, SourceId};
use logsy_parser::{Nearest, NearestInSource, UtcTimestamp};

use super::task_answer::TaskFor;
use crate::timeline::BuiltTimeline;
use crate::{
    Availability, Freshness, LeftOutReason, LinePosition, Moment, MomentAnswer, MomentOutcome,
    Selection, SessionSource, Side, Tab, TabContent, TabId, TabPlace, Workbench,
};

/// An answer, and the event that the source's views go to, if it has one.
type Found = (MomentOutcome, Option<EventRef>);

impl Workbench {
    /// Moves the views of every source but that of row `index` of the timeline
    /// to the event nearest to its time, and stops them from following. A
    /// source without an answer is not moved and follows on.
    /// [`ActiveTimeline::moment`](crate::ActiveTimeline::moment) has the
    /// answers.
    pub fn show_moment(&mut self, index: usize) {
        let Some(current) = &self.timelining.current else {
            return;
        };
        let Some(built) = &current.built else {
            return;
        };
        let Some(entry) = built.timeline.entry(index) else {
            return;
        };
        let own = entry.event().provenance().source();
        let mut moment = Moment {
            at: entry.timestamp(),
            is_filtered: built.is_filtered,
            answers: Vec::new(),
        };
        let mut targets = Vec::new();
        if let Some(at) = moment.at {
            let nearest = built.timeline.nearest(at);
            for (source, label) in self.other_sources(built, own) {
                let has_grown = current.freshness(source) == Freshness::Grown;
                let (outcome, event) = self.answer(built, source, at, &nearest, has_grown);
                targets.extend(event.map(|event| (moment.answers.len(), event)));
                moment.answers.push(MomentAnswer {
                    source,
                    label,
                    outcome,
                });
            }
        }
        for (place, event) in targets {
            if !self.move_views(event)
                && let Some(answer) = moment.answers.get_mut(place)
            {
                answer.outcome = MomentOutcome::Stale;
            }
        }
        if let Some(current) = &mut self.timelining.current {
            current.moment = Some(moment);
        }
        self.signal.updated();
    }

    /// Shows the tab of `source` that was shown last, if it has one.
    pub fn show_source(&mut self, source: SourceId) {
        let tabs = self.tabs_of(source).into_iter();
        if let Some(tab) = tabs.min_by_key(|tab| self.previewing.shown_ago(*tab)) {
            self.session.activate(tab);
            self.signal.updated();
        }
    }

    fn tabs_of(&self, source: SourceId) -> Vec<TabId> {
        let tabs = self.session.tabs().iter();
        let of = tabs.filter(|tab| tab.source() == Some(source));
        of.map(Tab::id).collect()
    }

    /// The open sources, then those of the timeline that were closed since,
    /// without `own`, each with its name.
    fn other_sources(&self, built: &BuiltTimeline, own: SourceId) -> Vec<(SourceId, String)> {
        let mut titles = self.session.source_titles();
        let mut sources: Vec<_> = self
            .session
            .sources()
            .iter()
            .map(|one| {
                let title = titles.remove(&one.id());
                (one.id(), title.unwrap_or_else(|| one.label().to_owned()))
            })
            .collect();
        let read = built.read.iter().map(|one| (one.source, &one.label));
        let left_out = built.left_out.iter().map(|one| (one.source, &one.label));
        for (source, label) in read.chain(left_out) {
            if self.session.source(source).is_none() {
                sources.push((source, label.clone()));
            }
        }
        sources.retain(|(source, _)| *source != own);
        sources
    }

    /// What `source` answers to the moment `at`, of which `nearest` are the
    /// timeline's events.
    fn answer(
        &self,
        built: &BuiltTimeline,
        source: SourceId,
        at: UtcTimestamp,
        nearest: &[NearestInSource],
        has_grown: bool,
    ) -> Found {
        let none = |outcome| (outcome, None);
        let not_read = |why: &str| none(MomentOutcome::NotInTimeline(why.to_owned()));
        let Some(file) = self.session.source(source).map(SessionSource::file) else {
            return none(MomentOutcome::Closed);
        };
        let Some(file) = file else {
            return none(MomentOutcome::NotOpen);
        };
        if let Some(left) = built.left_out.iter().find(|one| one.source == source) {
            return match &left.reason {
                LeftOutReason::Reading(problem) => not_read(&problem.to_string()),
                LeftOutReason::NotOpen(_) => {
                    not_read("it was not open when the timeline was built")
                }
            };
        }
        let Some(read) = built.read.iter().find(|one| one.source == source) else {
            return not_read("it was not there when the timeline was built");
        };
        let filter = built.source_filter.as_ref();
        if filter.is_some_and(|shown| !shown.contains(&source)) {
            return none(MomentOutcome::HiddenByFilter);
        }
        if file.generation != read.generation {
            return none(MomentOutcome::Stale);
        }
        let mut reports = built.timeline.reports().iter();
        let is_partly_read =
            reports.any(|report| report.source == source && report.result.is_err());
        let mut answers = nearest.iter();
        // Every source that was read has an answer.
        let Some(answer) = answers.find(|one| one.source == source) else {
            return not_read("it was not there when the timeline was built");
        };
        match answer.nearest {
            Nearest::NoTimedEvents => none(MomentOutcome::NoTimedEvents {
                is_filtered: built.is_filtered,
                is_partly_read,
                has_grown,
            }),
            Nearest::Unknown => none(MomentOutcome::Unknown),
            Nearest::Event {
                index,
                distance,
                beyond_cap,
            } => {
                let availability = self.availability_of(source);
                if matches!(availability, Availability::Unreachable(_)) {
                    return none(MomentOutcome::Unreachable);
                }
                let entry = built.timeline.entry(index);
                let found = entry.and_then(|entry| {
                    let event = entry.event_in(file.generation).ok()?;
                    Some((event, entry.timestamp()?))
                });
                let Some((event, found_at)) = found else {
                    return none(MomentOutcome::Stale);
                };
                let side = match found_at.cmp(&at) {
                    Ordering::Less => Side::Earlier,
                    Ordering::Equal => Side::Same,
                    Ordering::Greater => Side::Later,
                };
                let outcome = MomentOutcome::Moved {
                    distance,
                    side,
                    may_be_nearer: beyond_cap,
                    is_filtered: built.is_filtered,
                    is_partly_read,
                    has_grown,
                    is_missing: availability == Availability::Missing,
                };
                (outcome, Some(event))
            }
        }
    }

    /// Whether the file of `source` can be read now, as its views know it.
    fn availability_of(&self, source: SourceId) -> Availability {
        let mut tabs = self.session.tabs().iter();
        let follow = tabs.find_map(|tab| match tab.content() {
            TabContent::Source(one) if one.source() == source => match one.place() {
                TabPlace::Ready { follow, .. } => Some(follow),
                TabPlace::Pending(_) => None,
            },
            _ => None,
        });
        follow.map_or(Availability::Live, |follow| follow.availability())
    }

    /// Marks the start of `event` in every tab of its source and stays there.
    /// Returns whether every tab could: one that is of another file cannot.
    fn move_views(&mut self, event: EventRef) -> bool {
        let provenance = event.provenance();
        let source = provenance.source();
        let start = event.span().start();
        let mark = Selection::new(source, provenance.generation(), start, start);
        let mut all = true;
        for tab in self.tabs_of(source) {
            let Some(source_tab) = self.session.source_tab_mut(tab) else {
                continue;
            };
            let TabPlace::Ready { follow, selection } = source_tab.place_mut() else {
                all = false;
                continue;
            };
            if follow.pause_at(Some(LinePosition::from(event))).is_err() {
                all = false;
                continue;
            }
            *selection = Some(mark);
            // Its rows would keep their own place, and pause there again: the
            // next ones start at the line.
            self.reads.close_view(TaskFor::Rows(tab).view());
            self.rows.remove(&tab);
        }
        all
    }
}
