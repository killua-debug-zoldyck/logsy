//! One moment of the timeline shown in the other sources.

use std::time::Duration;

use logsy_app::{
    Availability, Freshness, Moment, MomentOutcome, SearchInput, Side, TabContent, TabId, TabPlace,
    TextChange, TimelineFilterChange, WorkbenchConfig, parse_time_range,
};
use logsy_model::SourceId;
use logsy_parser::{Severity, SeverityFilter, TimelineCap, TimelineConfig};

use crate::support::{Bench, json, json_line, must, some, text_in_utc, text_line};

/// Events at these seconds after 09:15:00, one line each.
pub(crate) fn log(seconds: impl IntoIterator<Item = u32>) -> String {
    seconds
        .into_iter()
        .map(|at| text_line(at, "INFO", &format!("at {at}")))
        .collect()
}

/// The row of the event on `line` of the source that is named `label`.
pub(crate) fn row_of(bench: &mut Bench, label: &str, line: u64) -> usize {
    let rows = bench.rows();
    some(rows.iter().position(|row| *row == (label.to_owned(), line)))
}

pub(crate) fn show(bench: &mut Bench, label: &str, line: u64) -> Moment {
    let row = row_of(bench, label, line);
    bench.bench().show_moment(row);
    bench.frame();
    some(bench.active().moment()).clone()
}

pub(crate) fn outcome(moment: &Moment, source: SourceId) -> MomentOutcome {
    let mut answers = moment.answers.iter();
    some(answers.find(|one| one.source == source))
        .outcome
        .clone()
}

/// The distance and side of a source that was moved, and nothing else said.
pub(crate) fn moved(seconds: u64, side: Side) -> MomentOutcome {
    MomentOutcome::Moved {
        distance: Duration::from_secs(seconds),
        side,
        may_be_nearer: false,
        is_filtered: false,
        is_partly_read: false,
        has_grown: false,
        is_missing: false,
    }
}

pub(crate) fn tabs_of(bench: &mut Bench, source: SourceId) -> Vec<TabId> {
    let tabs = bench.bench().session().tabs();
    let of = tabs.iter().filter(|tab| tab.source() == Some(source));
    of.map(|tab| tab.id()).collect()
}

/// Whether `tab` follows its file, and the first selected byte.
pub(crate) fn place(bench: &mut Bench, tab: TabId) -> (bool, Option<u64>) {
    let tab = some(bench.bench().session().tab(tab));
    let TabContent::Source(source) = tab.content() else {
        panic!("not a log");
    };
    match source.place() {
        TabPlace::Ready { follow, selection } => (
            follow.is_following(),
            selection.map(|one| one.start().get()),
        ),
        TabPlace::Pending(_) => panic!("not open"),
    }
}

/// The byte at which line `line` (from 1) of `text` starts.
pub(crate) fn offset(text: &str, line: usize) -> u64 {
    let before = text.split_inclusive('\n').take(line - 1);
    before.map(|one| one.len() as u64).sum()
}

#[test]
fn other_sources_move_to_their_nearest_line_and_say_the_distance_and_side() {
    let mut bench = Bench::new();
    let a = bench.log("a.log", &log([10, 100]), text_in_utc());
    let b_text = log([0, 13, 60]);
    let b = bench.log("b.log", &b_text, text_in_utc());
    let c_text = log([2, 8, 60]);
    let c = bench.log("c.log", &c_text, text_in_utc());
    let d = bench.log("d.log", &log([10]), text_in_utc());
    let timeline = bench.build();
    let moment = show(&mut bench, "a.log", 1);
    assert_eq!(
        moment.at.map(|at| at.to_string()).as_deref(),
        Some("2026-03-01T09:15:10Z")
    );
    assert!(!moment.is_filtered);
    let answered: Vec<_> = moment
        .answers
        .iter()
        .map(|one| (one.source, one.label.as_str()))
        .collect();
    assert_eq!(answered, [(b, "b.log"), (c, "c.log"), (d, "d.log")]);
    assert_eq!(outcome(&moment, b), moved(3, Side::Later));
    assert_eq!(outcome(&moment, c), moved(2, Side::Earlier));
    assert_eq!(outcome(&moment, d), moved(0, Side::Same));
    let b_tab = tabs_of(&mut bench, b)[0];
    assert_eq!(place(&mut bench, b_tab), (false, Some(offset(&b_text, 2))));
    let c_tab = tabs_of(&mut bench, c)[0];
    assert_eq!(place(&mut bench, c_tab), (false, Some(offset(&c_text, 2))));
    // The entry's own source stays as it was, and so does what is shown.
    let a_tab = tabs_of(&mut bench, a)[0];
    assert_eq!(place(&mut bench, a_tab), (true, None));
    assert_eq!(bench.bench().session().active(), Some(timeline));
}

#[test]
fn of_two_as_near_the_earlier_one_is_taken() {
    let mut bench = Bench::new();
    bench.log("a.log", &log([10]), text_in_utc());
    let b_text = log([5, 15]);
    let b = bench.log("b.log", &b_text, text_in_utc());
    bench.build();
    let moment = show(&mut bench, "a.log", 1);
    assert_eq!(outcome(&moment, b), moved(5, Side::Earlier));
    let tab = tabs_of(&mut bench, b)[0];
    assert_eq!(place(&mut bench, tab).1, Some(0));
}

#[test]
fn a_moved_view_stays_and_one_without_an_answer_keeps_following() {
    let mut bench = Bench::new();
    bench.log("a.log", &log([10]), text_in_utc());
    let b_text = log(0..200);
    let b = bench.log("b.log", &b_text, text_in_utc());
    let c = bench.log("c.log", "no time here\n", text_in_utc());
    bench.build();
    let moment = show(&mut bench, "a.log", 1);
    assert!(matches!(
        outcome(&moment, c),
        MomentOutcome::NoTimedEvents { .. }
    ));
    let b_tab = tabs_of(&mut bench, b)[0];
    let c_tab = tabs_of(&mut bench, c)[0];
    bench.append("b.log", &log([300]));
    bench.append("c.log", "more\n");
    bench.bench().session_mut().activate(b_tab);
    bench.wait("the line at the top", |bench| {
        bench.view().is_some_and(|view| {
            view.follow.new_lines() == 1
                && !view.rows.is_waiting()
                && view.rows.top().line == Some(11)
        })
    });
    bench.frames_for_a_while();
    let view = some(bench.bench().view());
    assert!(!view.follow.is_following(), "it stays");
    assert_eq!(view.rows.top().offset.get(), offset(&b_text, 11));
    assert!(place(&mut bench, c_tab).0, "c.log was not moved");
}

#[test]
fn every_tab_of_a_moved_source_moves_also_one_that_was_shown_before() {
    let mut bench = Bench::new();
    bench.log("a.log", &log([10]), text_in_utc());
    let b_text = log(0..300);
    let b = bench.log("b.log", &b_text, text_in_utc());
    let first = tabs_of(&mut bench, b)[0];
    let second = some(must(bench.bench().session_mut().another_tab(first)));
    // Both were shown at the end of the file, so that both have rows.
    for tab in [first, second] {
        bench.bench().session_mut().activate(tab);
        bench.wait("the end", |bench| {
            bench.view().is_some_and(|view| {
                !view.rows.is_waiting() && view.rows.top().line.is_some_and(|line| line > 200)
            })
        });
    }
    bench.build();
    show(&mut bench, "a.log", 1);
    for tab in [first, second] {
        assert_eq!(place(&mut bench, tab), (false, Some(offset(&b_text, 11))));
        bench.bench().session_mut().activate(tab);
        bench.wait("the line at the top", |bench| {
            bench
                .view()
                .is_some_and(|view| !view.rows.is_waiting() && view.rows.top().line == Some(11))
        });
        bench.frames_for_a_while();
        let view = some(bench.bench().view());
        assert!(!view.follow.is_following());
        assert_eq!(view.rows.top().offset.get(), offset(&b_text, 11));
    }
}

#[test]
fn a_source_without_timed_events_says_so() {
    let mut bench = Bench::new();
    bench.log("a.log", &log([10]), text_in_utc());
    let b = bench.log("b.log", "no time here\n", text_in_utc());
    let e = bench.log("e.log", "", text_in_utc());
    bench.build();
    let moment = show(&mut bench, "a.log", 1);
    let none = MomentOutcome::NoTimedEvents {
        is_filtered: false,
        is_partly_read: false,
        has_grown: false,
    };
    assert_eq!(outcome(&moment, b), none);
    assert_eq!(outcome(&moment, e), none);
}

fn errors_only() -> TimelineFilterChange {
    TimelineFilterChange {
        severity: Some(SeverityFilter::of(&[Severity::Error])),
        ..TimelineFilterChange::default()
    }
}

#[test]
fn under_filters_the_answers_are_of_the_events_shown() {
    let mut bench = Bench::new();
    let lines = |at: u32| text_line(at, "ERROR", "broke");
    bench.log("a.log", &lines(10), text_in_utc());
    let b_text = format!("{}{}", text_line(9, "INFO", "near"), lines(40));
    let b = bench.log("b.log", &b_text, text_in_utc());
    let c = bench.log("c.log", &text_line(10, "INFO", "hidden"), text_in_utc());
    bench.build();
    bench.bench().set_timeline_filter(errors_only());
    bench.wait_for_end();
    let moment = show(&mut bench, "a.log", 1);
    assert!(moment.is_filtered);
    let MomentOutcome::Moved {
        distance,
        is_filtered,
        ..
    } = outcome(&moment, b)
    else {
        panic!("{:?}", moment.answers);
    };
    assert_eq!((distance.as_secs(), is_filtered), (30, true));
    assert_eq!(
        outcome(&moment, c),
        MomentOutcome::NoTimedEvents {
            is_filtered: true,
            is_partly_read: false,
            has_grown: false,
        }
    );
}

#[test]
fn a_cut_timeline_says_unknown_or_not_certain() {
    let mut bench = Bench::with(WorkbenchConfig {
        timeline: TimelineConfig {
            cap: must(TimelineCap::new(3)),
            ..TimelineConfig::default()
        },
        ..WorkbenchConfig::default()
    });
    bench.log("a.log", &log([10]), text_in_utc());
    let b = bench.log("b.log", &log([1, 2, 90]), text_in_utc());
    let c = bench.log("c.log", &log([50]), text_in_utc());
    bench.build();
    let moment = show(&mut bench, "a.log", 1);
    let MomentOutcome::Moved { may_be_nearer, .. } = outcome(&moment, b) else {
        panic!("{:?}", moment.answers);
    };
    assert!(may_be_nearer);
    assert_eq!(outcome(&moment, c), MomentOutcome::Unknown);
    let c_tab = tabs_of(&mut bench, c)[0];
    assert!(place(&mut bench, c_tab).0);
}

#[test]
fn a_source_hidden_by_the_source_filter_says_so_and_stays() {
    let mut bench = Bench::new();
    let a = bench.log("a.log", &log([10]), text_in_utc());
    let b = bench.log("b.log", &log([10]), text_in_utc());
    bench.build();
    bench.bench().set_timeline_filter(TimelineFilterChange {
        sources: Some([a].into_iter().collect()),
        ..TimelineFilterChange::default()
    });
    bench.wait_for_end();
    let moment = show(&mut bench, "a.log", 1);
    assert!(!moment.is_filtered, "the sources are not said as a filter");
    assert_eq!(outcome(&moment, b), MomentOutcome::HiddenByFilter);
    let tab = tabs_of(&mut bench, b)[0];
    assert_eq!(place(&mut bench, tab), (true, None));
}

#[test]
fn a_left_out_and_a_later_opened_source_are_not_in_the_timeline() {
    let mut bench = Bench::new();
    bench.log("a.log", &log([10]), text_in_utc());
    let b = bench.log("b.log", &log([10]), logsy_app::ReadingChoice::default());
    bench.build();
    let c = bench.log("c.log", &log([10]), text_in_utc());
    let tabs: Vec<_> = bench
        .bench()
        .session()
        .tabs()
        .iter()
        .map(|tab| tab.id())
        .collect();
    let timeline = some(
        tabs.into_iter()
            .find(|tab| some(bench.bench().session().tab(*tab)).source().is_none()),
    );
    bench.bench().session_mut().activate(timeline);
    bench.frame();
    let moment = show(&mut bench, "a.log", 1);
    let not_read = |source| match outcome(&moment, source) {
        MomentOutcome::NotInTimeline(why) => why,
        other => panic!("{other:?}"),
    };
    assert!(not_read(b).contains("profile"), "{}", not_read(b));
    assert_eq!(not_read(c), "it was not there when the timeline was built");
    let tab = tabs_of(&mut bench, c)[0];
    assert_eq!(place(&mut bench, tab), (true, None));
}

/// Two logs and their timeline.
pub(crate) fn two() -> (Bench, SourceId) {
    let mut bench = Bench::new();
    bench.log("a.log", &log([10]), text_in_utc());
    let b = bench.log("b.log", &log([0, 11, 12]), text_in_utc());
    bench.build();
    (bench, b)
}

pub(crate) fn wait_for(bench: &mut Bench, source: SourceId, freshness: Freshness) {
    bench.wait("the change", |bench| {
        some(bench.timeline()).freshness(source) == freshness
    });
}

#[test]
fn a_rotated_source_is_stale_and_does_not_move() {
    let (mut bench, b) = two();
    let path = bench.folder.join("b.log");
    must(std::fs::rename(&path, path.with_extension("old")));
    bench.write("b.log", &log([0]));
    wait_for(&mut bench, b, Freshness::Replaced);
    let tab = tabs_of(&mut bench, b)[0];
    let before = place(&mut bench, tab);
    let moment = show(&mut bench, "a.log", 1);
    assert_eq!(outcome(&moment, b), MomentOutcome::Stale);
    assert_eq!(place(&mut bench, tab), before);
}

#[test]
fn an_answer_becomes_stale_or_closed_with_its_source() {
    let (mut bench, b) = two();
    let moment = show(&mut bench, "a.log", 1);
    assert_eq!(outcome(&moment, b), moved(1, Side::Later));
    bench.write("b.log", "x\n");
    wait_for(&mut bench, b, Freshness::Replaced);
    let answer = |bench: &mut Bench| outcome(some(bench.active().moment()), b);
    assert_eq!(answer(&mut bench), MomentOutcome::Stale);
    let tab = tabs_of(&mut bench, b)[0];
    bench.bench().session_mut().close(tab);
    wait_for(&mut bench, b, Freshness::Closed);
    assert_eq!(answer(&mut bench), MomentOutcome::Closed);
}

#[test]
fn a_closed_source_and_one_not_open_say_so() {
    let (mut bench, b) = two();
    let tab = tabs_of(&mut bench, b)[0];
    bench.bench().session_mut().close(tab);
    wait_for(&mut bench, b, Freshness::Closed);
    let moment = show(&mut bench, "a.log", 1);
    assert_eq!(outcome(&moment, b), MomentOutcome::Closed);
    must(bench.bench().session_mut().reopen_closed());
    // Not polled, so it is still opening.
    let row = row_of(&mut bench, "a.log", 1);
    bench.bench().show_moment(row);
    let moment = some(bench.active().moment()).clone();
    assert_eq!(outcome(&moment, b), MomentOutcome::NotOpen);
}

#[test]
fn a_missing_file_moves_and_is_reported() {
    let (mut bench, b) = two();
    let path = bench.folder.join("b.log");
    must(std::fs::rename(&path, path.with_extension("gone")));
    let tab = tabs_of(&mut bench, b)[0];
    bench.wait("the file to be missed", |bench| {
        let tab = some(bench.session().tab(tab));
        matches!(tab.content(), TabContent::Source(source) if matches!(
            source.place(),
            TabPlace::Ready { follow, .. } if follow.availability() == Availability::Missing
        ))
    });
    let moment = show(&mut bench, "a.log", 1);
    let MomentOutcome::Moved { is_missing, .. } = outcome(&moment, b) else {
        panic!("{:?}", moment.answers);
    };
    assert!(is_missing);
    assert!(!place(&mut bench, tab).0);
}

#[test]
fn a_grown_source_is_noted() {
    let (mut bench, b) = two();
    bench.append("b.log", &log([20]));
    wait_for(&mut bench, b, Freshness::Grown);
    let moment = show(&mut bench, "a.log", 1);
    let MomentOutcome::Moved { has_grown, .. } = outcome(&moment, b) else {
        panic!("{:?}", moment.answers);
    };
    assert!(has_grown);
}

#[test]
fn an_event_without_a_time_has_no_moment() {
    let mut bench = Bench::new();
    let a = format!("{{\"level\":\"info\"}}\n{}", json_line(10, "info", "a"));
    bench.log("a.jsonl", &a, json());
    let b = bench.log("b.log", &log([10]), text_in_utc());
    bench.build();
    let row = some(
        bench
            .rows()
            .iter()
            .position(|row| *row == ("a.jsonl".to_owned(), 1)),
    );
    bench.bench().show_moment(row);
    let moment = some(bench.active().moment()).clone();
    assert_eq!((moment.at, moment.answers.len()), (None, 0));
    let tab = tabs_of(&mut bench, b)[0];
    assert_eq!(place(&mut bench, tab), (true, None));
}

#[test]
fn a_row_that_is_not_there_has_no_moment_and_a_new_build_drops_the_answers() {
    let (mut bench, _) = two();
    bench.bench().show_moment(100);
    assert!(bench.active().moment().is_none());
    show(&mut bench, "a.log", 1);
    bench.bench().build_timeline_now();
    assert!(bench.active().moment().is_none());
}

#[test]
fn showing_a_source_of_the_answers_shows_the_tab_of_it_shown_last() {
    let (mut bench, b) = two();
    let first = tabs_of(&mut bench, b)[0];
    let second = some(must(bench.bench().session_mut().another_tab(first)));
    let timeline = some(must(bench.bench().open_timeline().map(Some)));
    for tab in [second, first, timeline] {
        bench.bench().session_mut().activate(tab);
        bench.frame();
    }
    bench.bench().show_source(b);
    assert_eq!(bench.bench().session().active(), Some(first));
    bench.bench().session_mut().activate(second);
    bench.frame();
    bench.bench().session_mut().activate(timeline);
    bench.frame();
    bench.bench().show_source(b);
    assert_eq!(bench.bench().session().active(), Some(second));
}

#[test]
fn a_time_filter_and_a_text_filter_are_said_too() {
    let time = TimelineFilterChange {
        time: must(parse_time_range("2026-03-01 09:15:00", "")),
        ..TimelineFilterChange::default()
    };
    let text = TimelineFilterChange {
        text: TextChange::Set(SearchInput {
            text: "at".to_owned(),
            ..SearchInput::default()
        }),
        ..TimelineFilterChange::default()
    };
    for filter in [time, text] {
        let (mut bench, _) = two();
        bench.bench().set_timeline_filter(filter);
        bench.wait_for_end();
        assert!(show(&mut bench, "a.log", 1).is_filtered);
    }
}

#[test]
fn a_source_not_read_to_its_end_is_not_said_to_have_no_timed_event() {
    let mut bench = Bench::new();
    let locked = bench.log("locked.log", &log([0]), text_in_utc());
    bench.log("good.log", &log([1]), text_in_utc());
    // Windows refuses to read a part that another handle holds locked.
    let holder = must(std::fs::File::open(bench.folder.join("locked.log")));
    must(holder.lock());
    bench.build();
    let moment = show(&mut bench, "good.log", 1);
    assert_eq!(
        outcome(&moment, locked),
        MomentOutcome::NoTimedEvents {
            is_filtered: false,
            is_partly_read: true,
            has_grown: false,
        }
    );
    must(holder.unlock());
}

#[test]
fn a_replaced_source_without_timed_events_is_stale_too() {
    let mut bench = Bench::new();
    bench.log("a.log", &log([10]), text_in_utc());
    let b = bench.log("b.log", "no time here\n", text_in_utc());
    bench.build();
    bench.write("b.log", "x\n");
    wait_for(&mut bench, b, Freshness::Replaced);
    // At once, before the next frame looks at the sources again.
    let row = row_of(&mut bench, "a.log", 1);
    bench.bench().show_moment(row);
    let moment = some(bench.active().moment()).clone();
    assert_eq!(outcome(&moment, b), MomentOutcome::Stale);
}
