use logsy_model::{CancellationToken, SourceId};

use crate::event_reader::{EventReader, NextEvent};
use crate::timeline_filter::HiddenBy;
use crate::{
    EventClock, EventReadError, Mergeable, Placement, SearchConfig, TimedSource, TimelineEntry,
    TimelineFilter, Untimed, UtcTimestamp,
};

/// One source of a timeline.
#[derive(Clone, Copy, Debug)]
pub struct TimelineInput<'a> {
    /// The open source with its profile and time zone.
    pub source: TimedSource<'a>,
    /// The name shown on its events, such as the file name.
    pub label: &'a str,
}

/// One source's result, reported whether it succeeded or failed.
#[derive(Debug)]
pub struct TimelineSourceReport {
    /// The source.
    pub source: SourceId,
    /// What happened. After a failure, the events read before it stay in the
    /// timeline.
    pub result: Result<SourceReadOutcome, EventReadError>,
}

/// How reading one source ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceReadOutcome {
    /// It was read to the length it had at the start.
    Read {
        /// Its events, hidden ones included.
        events: u64,
    },
    /// The token was cancelled.
    Cancelled,
}

/// Reads one source's events for the merge, deciding for each whether the
/// filter hides it while its text is at hand.
pub(crate) struct SourceEvents<'a, 'c> {
    reader: Option<EventReader<'a>>,
    clock: EventClock<'a>,
    input: TimedSource<'a>,
    filter: &'c TimelineFilter,
    cancel: &'c CancellationToken,
    rank: u32,
    end: u64,
    outcome: Option<Result<SourceReadOutcome, EventReadError>>,
}

/// One event read from a source.
pub(crate) struct ReadEvent {
    /// Its place is filled in by the merge.
    entry: TimelineEntry,
    time: Result<UtcTimestamp, Untimed>,
    hidden: Option<HiddenBy>,
}

/// One event at its place in the merge.
pub(crate) struct PlacedEvent {
    pub(crate) entry: TimelineEntry,
    pub(crate) untimed: Option<Untimed>,
    pub(crate) hidden: Option<HiddenBy>,
}

impl<'a, 'c> SourceEvents<'a, 'c> {
    pub(crate) fn new(
        input: &TimedSource<'a>,
        rank: u32,
        filter: &'c TimelineFilter,
        config: &SearchConfig,
        cancel: &'c CancellationToken,
    ) -> Self {
        let (reader, outcome) = match EventReader::new(&input.source, config) {
            Ok(reader) => (Some(reader), None),
            Err(error) => (None, Some(Err(error))),
        };
        Self {
            end: reader.as_ref().map_or(0, EventReader::end),
            reader,
            clock: EventClock::new(input),
            input: *input,
            filter,
            cancel,
            rank,
            outcome,
        }
    }

    /// The length that will be read.
    pub(crate) fn end(&self) -> u64 {
        self.end
    }

    /// How it ended. A source that was not read to its end was cancelled.
    pub(crate) fn report(self) -> TimelineSourceReport {
        TimelineSourceReport {
            source: self.input.source.source,
            result: self.outcome.unwrap_or(Ok(SourceReadOutcome::Cancelled)),
        }
    }

    fn read(&mut self) -> Option<ReadEvent> {
        let reader = self.reader.as_mut()?;
        let ended = match reader.next_event(self.cancel) {
            Ok(NextEvent::Event(event)) => {
                let time = self.clock.place(&event).map(|placed| placed.instant());
                let severity = self.input.source.profile.severity_of(event.first_line());
                return Some(ReadEvent {
                    hidden: self.filter.hides(&event, time.ok(), severity),
                    entry: TimelineEntry {
                        event: event.event(),
                        position: None,
                        rank: self.rank,
                        placement: Placement::Untimed,
                        severity,
                        truncated: event.is_truncated(),
                    },
                    time,
                });
            }
            Ok(NextEvent::Cancelled) => Ok(SourceReadOutcome::Cancelled),
            Ok(NextEvent::End) => Ok(SourceReadOutcome::Read {
                events: reader.read_so_far().0,
            }),
            Err(error) => Err(error),
        };
        self.outcome = Some(ended);
        // Its buffers are not needed while the other sources are read.
        self.reader = None;
        None
    }
}

impl Iterator for SourceEvents<'_, '_> {
    type Item = ReadEvent;

    fn next(&mut self) -> Option<ReadEvent> {
        self.read()
    }
}

impl Mergeable for ReadEvent {
    type Merged = PlacedEvent;

    fn timestamp(&self) -> Option<UtcTimestamp> {
        self.time.ok()
    }

    fn placed(self, placement: Placement, position: Option<UtcTimestamp>) -> PlacedEvent {
        PlacedEvent {
            entry: TimelineEntry {
                placement,
                position,
                ..self.entry
            },
            untimed: self.time.err(),
            hidden: self.hidden,
        }
    }
}
