//! What showing one moment of the timeline did in the other sources:
//! one answer for each, and the words for it.

use std::fmt;
use std::time::Duration;

use logsy_model::SourceId;
use logsy_parser::UtcTimestamp;

use crate::Freshness;

/// On which side of the chosen moment an event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Before it.
    Earlier,
    /// At it.
    Same,
    /// After it.
    Later,
}

/// What happened to one source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MomentOutcome {
    /// Its views show its nearest event and do not follow any more.
    Moved {
        /// The time between that event and the moment.
        distance: Duration,
        /// Whether the event is before or after the moment.
        side: Side,
        /// Whether a nearer event may be among those beyond the cap.
        may_be_nearer: bool,
        /// Whether only the events that the filters show were considered.
        is_filtered: bool,
        /// Whether the source was not read to its end.
        is_partly_read: bool,
        /// Whether lines were added that are not in the timeline.
        has_grown: bool,
        /// Whether the file was not found at its path.
        is_missing: bool,
    },
    /// No event of it in the timeline has a time.
    NoTimedEvents {
        /// Whether the filters may hide some.
        is_filtered: bool,
        /// Whether the source was not read to its end.
        is_partly_read: bool,
        /// Whether lines were added that are not in the timeline.
        has_grown: bool,
    },
    /// The timeline was cut at its cap and keeps no event of it with a time.
    Unknown,
    /// The source filter hides it.
    HiddenByFilter,
    /// Its file is not the one that the timeline read.
    Stale,
    /// Its file is not open.
    NotOpen,
    /// Its file could not be reached, so its views were left as they were.
    Unreachable,
    /// It was closed.
    Closed,
    /// It was closed and is open again, which the timeline does not know.
    Reopened,
    /// It was not read for the timeline, with why.
    NotInTimeline(String),
}

/// The answer for one source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MomentAnswer {
    /// The source.
    pub source: SourceId,
    /// Its name.
    pub label: String,
    /// What happened to it.
    pub outcome: MomentOutcome,
}

/// One moment of the timeline shown in the other sources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    /// The time of the chosen event; `None` if it has none, and then nothing
    /// was moved.
    pub at: Option<UtcTimestamp>,
    /// Whether a filter other than that of the sources was on.
    pub is_filtered: bool,
    /// One for each source but that of the chosen event.
    pub answers: Vec<MomentAnswer>,
}

impl Moment {
    /// Takes over how a source that the timeline read changed since the
    /// answers were given, so that none goes on saying what is not so.
    pub(crate) fn note(&mut self, source: SourceId, freshness: Freshness, is_open: bool) {
        let answers = self.answers.iter_mut();
        for answer in answers.filter(|answer| answer.source == source) {
            answer.outcome.note(freshness, is_open);
        }
    }
}

impl MomentOutcome {
    fn note(&mut self, freshness: Freshness, is_open: bool) {
        match (freshness, &mut *self) {
            (Freshness::Closed, _) => *self = Self::Closed,
            // It was not there to move, and now it is.
            (_, Self::Closed | Self::NotOpen) if is_open => *self = Self::Reopened,
            // It is back, but still opening or it could not be opened.
            (_, Self::Closed | Self::NotOpen) => *self = Self::NotOpen,
            (_, Self::Reopened) => {}
            (Freshness::Replaced, _) => *self = Self::Stale,
            (
                Freshness::Grown,
                Self::Moved { has_grown, .. } | Self::NoTimedEvents { has_grown, .. },
            ) => *has_grown = true,
            (Freshness::Grown | Freshness::Unchanged, _) => {}
        }
    }
}

const MORE_LINES: &str = "; lines added since are not in the timeline";
const CUT_SHORT: &str = "; it was not read to its end";

impl fmt::Display for MomentOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Moved {
                distance,
                side,
                may_be_nearer,
                is_filtered,
                is_partly_read,
                has_grown,
                is_missing,
            } => {
                // The distance first: a narrow row cuts the end.
                formatter.write_str("moved, ")?;
                match side {
                    Side::Same => formatter.write_str("at the same time")?,
                    Side::Earlier => write!(formatter, "{} earlier", Span(*distance))?,
                    Side::Later => write!(formatter, "{} later", Span(*distance))?,
                }
                if *is_filtered {
                    formatter.write_str("; the nearest among the events shown")?;
                }
                if *may_be_nearer {
                    formatter.write_str("; not certain: a nearer event may be beyond the cap")?;
                }
                if *is_partly_read {
                    formatter.write_str(CUT_SHORT)?;
                }
                if *has_grown {
                    formatter.write_str(MORE_LINES)?;
                }
                if *is_missing {
                    formatter.write_str(
                        "; the file was missing, the view may be unable to show the line",
                    )?;
                }
                Ok(())
            }
            Self::NoTimedEvents {
                is_filtered,
                is_partly_read,
                has_grown,
            } => {
                // Only a whole, unfiltered log is known to have none.
                let is_all = !(*is_filtered || *is_partly_read || *has_grown);
                formatter.write_str(if is_all {
                    "not moved: it has no event with a time"
                } else {
                    "not moved: no event with a time among those in the timeline"
                })?;
                if *is_filtered {
                    formatter.write_str("; the filters may hide some")?;
                }
                if *is_partly_read {
                    formatter.write_str(CUT_SHORT)?;
                }
                if *has_grown {
                    formatter.write_str(MORE_LINES)?;
                }
                Ok(())
            }
            Self::Unknown => formatter.write_str(
                "not moved: the timeline keeps no event of it with a time, but it was cut at its \
                 cap, so there may be one",
            ),
            Self::HiddenByFilter => formatter.write_str("not moved: the source filter hides it"),
            Self::Stale => formatter.write_str(
                "stale: its file was rotated, truncated or replaced; build the timeline again",
            ),
            Self::NotOpen => formatter.write_str("not moved: its file is not open"),
            Self::Closed => formatter.write_str("closed"),
            Self::Unreachable => formatter.write_str("not moved: its file could not be reached"),
            Self::Reopened => {
                formatter.write_str("closed and opened again; build the timeline again")
            }
            Self::NotInTimeline(why) => write!(formatter, "not moved: not in the timeline: {why}"),
        }
    }
}

/// A distance in time: to the millisecond below a minute, and to the whole
/// second below from there on.
struct Span(Duration);

impl fmt::Display for Span {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let millis = self.0.as_millis();
        let (seconds, rest) = (millis / 1_000, millis % 1_000);
        if millis == 0 {
            formatter.write_str("less than 1 ms")
        } else if seconds == 0 {
            write!(formatter, "{rest} ms")
        } else if seconds < 60 {
            if rest == 0 {
                write!(formatter, "{seconds} s")
            } else {
                write!(formatter, "{seconds}.{rest:03} s")
            }
        } else {
            let (minutes, seconds) = (seconds / 60, seconds % 60);
            let (hours, minutes) = (minutes / 60, minutes % 60);
            let (days, hours) = (hours / 24, hours % 24);
            let parts = [(days, "d"), (hours, "h"), (minutes, "min"), (seconds, "s")];
            let mut between = "";
            for (count, unit) in parts.into_iter().filter(|(count, _)| *count > 0) {
                write!(formatter, "{between}{count} {unit}")?;
                between = " ";
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(distance: Duration, side: Side) -> MomentOutcome {
        MomentOutcome::Moved {
            distance,
            side,
            may_be_nearer: false,
            is_filtered: false,
            is_partly_read: false,
            has_grown: false,
            is_missing: false,
        }
    }

    fn none(is_filtered: bool, is_partly_read: bool, has_grown: bool) -> String {
        MomentOutcome::NoTimedEvents {
            is_filtered,
            is_partly_read,
            has_grown,
        }
        .to_string()
    }

    #[test]
    fn a_distance_is_said_with_its_side() {
        let said = |distance, side| moved(distance, side).to_string();
        let millis = Duration::from_millis;
        assert_eq!(said(Duration::ZERO, Side::Same), "moved, at the same time");
        assert_eq!(
            said(Duration::from_nanos(5), Side::Later),
            "moved, less than 1 ms later"
        );
        assert_eq!(said(millis(250), Side::Earlier), "moved, 250 ms earlier");
        assert_eq!(said(millis(2_000), Side::Later), "moved, 2 s later");
        assert_eq!(said(millis(59_005), Side::Later), "moved, 59.005 s later");
        assert_eq!(said(millis(60_000), Side::Later), "moved, 1 min later");
        assert_eq!(
            said(millis(90_061_000), Side::Earlier),
            "moved, 1 d 1 h 1 min 1 s earlier"
        );
    }

    #[test]
    fn what_makes_a_move_less_certain_is_said() {
        let mut outcome = moved(Duration::from_secs(1), Side::Later);
        if let MomentOutcome::Moved {
            may_be_nearer,
            is_filtered,
            is_partly_read,
            has_grown,
            is_missing,
            ..
        } = &mut outcome
        {
            (*may_be_nearer, *is_filtered) = (true, true);
            (*is_partly_read, *has_grown) = (true, true);
            *is_missing = true;
        }
        assert_eq!(
            outcome.to_string(),
            "moved, 1 s later; the nearest among the events shown; not certain: a nearer \
             event may be beyond the cap; it was not read to its end; lines added since are not \
             in the timeline; the file was missing, the view may be unable to show the line"
        );
    }

    #[test]
    fn that_a_log_has_no_timed_event_is_claimed_only_of_the_whole_of_it() {
        assert_eq!(
            none(false, false, false),
            "not moved: it has no event with a time"
        );
        let among = "not moved: no event with a time among those in the timeline";
        assert_eq!(
            none(true, false, false),
            format!("{among}; the filters may hide some")
        );
        assert_eq!(
            none(false, true, false),
            format!("{among}; it was not read to its end")
        );
        assert_eq!(
            none(false, false, true),
            format!("{among}; lines added since are not in the timeline")
        );
    }

    #[test]
    fn every_reason_not_to_move_has_its_words() {
        assert_eq!(
            MomentOutcome::Unknown.to_string(),
            "not moved: the timeline keeps no event of it with a time, but it was cut at its cap, \
             so there may be one"
        );
        assert_eq!(
            MomentOutcome::HiddenByFilter.to_string(),
            "not moved: the source filter hides it"
        );
        assert_eq!(
            MomentOutcome::Stale.to_string(),
            "stale: its file was rotated, truncated or replaced; build the timeline again"
        );
        assert_eq!(
            MomentOutcome::NotOpen.to_string(),
            "not moved: its file is not open"
        );
        assert_eq!(MomentOutcome::Closed.to_string(), "closed");
        assert_eq!(
            MomentOutcome::Unreachable.to_string(),
            "not moved: its file could not be reached"
        );
        assert_eq!(
            MomentOutcome::Reopened.to_string(),
            "closed and opened again; build the timeline again"
        );
        assert_eq!(
            MomentOutcome::NotInTimeline("why".to_owned()).to_string(),
            "not moved: not in the timeline: why"
        );
    }
}
