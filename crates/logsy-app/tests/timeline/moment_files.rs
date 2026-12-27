//! A moment of the timeline and files that change or cannot be read.

use std::fs;

use logsy_app::{
    Availability, Freshness, MomentOutcome, Side, SourceStage, TabContent, TabId, TabPlace,
};
use logsy_model::SourceId;

use crate::moment::{log, moved, offset, outcome, place, row_of, show, tabs_of, two, wait_for};
use crate::support::{Bench, must, some, text_in_utc};

/// The answer for `source` as it is now.
fn answer(bench: &mut Bench, source: SourceId) -> MomentOutcome {
    outcome(some(bench.active().moment()), source)
}

/// `a.log` with events at 10 and 100 s, and `b.log` with one a second.
fn long() -> (Bench, SourceId, TabId, String) {
    let mut bench = Bench::new();
    bench.log("a.log", &log([10, 100]), text_in_utc());
    let text = log(0..200);
    let b = bench.log("b.log", &text, text_in_utc());
    bench.build();
    let tab = tabs_of(&mut bench, b)[0];
    (bench, b, tab, text)
}

fn availability(bench: &logsy_app::Workbench, tab: TabId) -> Option<Availability> {
    match bench.session().tab(tab)?.content() {
        TabContent::Source(source) => match source.place() {
            TabPlace::Ready { follow, .. } => Some(follow.availability()),
            TabPlace::Pending(_) => None,
        },
        TabContent::Timeline(_) | TabContent::Metrics(_) => None,
    }
}

/// Waits for the rows of the shown tab, and, if `at` is given, for them and
/// the anchor to start there.
fn read_top(bench: &mut Bench, at: Option<u64>) {
    bench.wait("the rows", |bench| {
        bench.view().is_some_and(|view| {
            let top = view.rows.top().offset;
            let anchor = view.follow.anchor().map(|one| one.position.offset.get());
            view.rows.row(top).is_some()
                && at.is_none_or(|at| top.get() == at && anchor == Some(at))
        })
    });
}

fn activate(bench: &mut Bench, tab: TabId) {
    bench.bench().session_mut().activate(tab);
}

/// Shows the tab of b.log with line 11 at the top, then the timeline again.
fn paused_at_line_11(bench: &mut Bench, tab: TabId, text: &str) -> u64 {
    let timeline = some(bench.bench().session().active());
    show(bench, "a.log", 1);
    activate(bench, tab);
    let at = offset(text, 11);
    read_top(bench, Some(at));
    activate(bench, timeline);
    bench.frame();
    at
}

#[test]
fn an_unreachable_file_is_not_moved_and_keeps_its_place() {
    let (mut bench, b, tab, text) = long();
    let at = paused_at_line_11(&mut bench, tab, &text);
    // Windows refuses to read a part that another handle holds locked.
    let holder = must(fs::File::open(bench.folder.join("b.log")));
    must(holder.lock());
    bench.wait("the lock to be noticed", |bench| {
        matches!(availability(bench, tab), Some(Availability::Unreachable(_)))
    });
    show(&mut bench, "a.log", 2);
    assert_eq!(answer(&mut bench, b), MomentOutcome::Unreachable);
    assert_eq!(place(&mut bench, tab), (false, Some(at)));
    activate(&mut bench, tab);
    bench.frames_for_a_while();
    let view = some(bench.bench().view());
    assert_eq!(view.rows.top().offset.get(), at);
    assert_eq!(
        view.follow
            .anchor()
            .map(|anchor| anchor.position.offset.get()),
        Some(at)
    );
    must(holder.unlock());
    bench.wait("the file to be back", |bench| {
        availability(bench, tab) == Some(Availability::Live)
    });
    // A read that failed is asked again once something changes.
    bench.append("b.log", &log([200]));
    read_top(&mut bench, Some(at));
}

/// Renames b.log away and waits until that is noticed.
fn remove(bench: &mut Bench, tab: TabId) -> std::path::PathBuf {
    let path = bench.folder.join("b.log");
    let gone = path.with_extension("gone");
    must(fs::rename(&path, &gone));
    bench.wait("the file to be missed", |bench| {
        availability(bench, tab) == Some(Availability::Missing)
    });
    gone
}

#[test]
fn a_moved_missing_file_shows_the_line() {
    let (mut bench, b, tab, text) = long();
    remove(&mut bench, tab);
    show(&mut bench, "a.log", 1);
    activate(&mut bench, tab);
    read_top(&mut bench, Some(offset(&text, 11)));
    assert!(matches!(
        answer(&mut bench, b),
        MomentOutcome::Moved {
            is_missing: true,
            ..
        }
    ));
}

/// b.log renamed away and held, so that its views can read nothing new.
fn missing_and_locked(bench: &mut Bench, tab: TabId) -> fs::File {
    let gone = remove(bench, tab);
    let holder = must(fs::File::open(gone));
    must(holder.lock());
    holder
}

/// Frames until the shown tab has failed to read, and a while longer.
fn fail_to_read(bench: &mut Bench, tab: TabId) {
    activate(bench, tab);
    bench.wait("the read to fail", |bench| {
        bench.view().is_some_and(|view| view.problem.is_some())
    });
    bench.frames_for_a_while();
}

/// The line at the top and at which the shown tab is paused.
fn shown_at(bench: &mut Bench) -> (u64, Option<u64>) {
    let view = some(bench.bench().view());
    let anchor = view.follow.anchor().map(|one| one.position.offset.get());
    (view.rows.top().offset.get(), anchor)
}

#[test]
fn a_view_that_cannot_read_stays_at_the_moved_line() {
    for was_paused in [false, true] {
        let (mut bench, b, tab, text) = long();
        if was_paused {
            paused_at_line_11(&mut bench, tab, &text);
        }
        let holder = missing_and_locked(&mut bench, tab);
        show(&mut bench, "a.log", 2);
        fail_to_read(&mut bench, tab);
        let at = offset(&text, 101);
        assert_eq!(shown_at(&mut bench), (at, Some(at)));
        assert_eq!(place(&mut bench, tab), (false, Some(at)));
        assert_eq!(
            availability(bench.bench(), tab),
            Some(Availability::Missing)
        );
        assert!(matches!(
            answer(&mut bench, b),
            MomentOutcome::Moved {
                is_missing: true,
                ..
            }
        ));
        must(holder.unlock());
    }
}

#[test]
fn what_the_user_does_after_a_move_stands_when_the_read_fails() {
    for follows_again in [false, true] {
        let (mut bench, _, tab, text) = long();
        let timeline = some(bench.bench().session().active());
        let holder = missing_and_locked(&mut bench, tab);
        show(&mut bench, "a.log", 1);
        if follows_again {
            activate(&mut bench, tab);
            bench.frame();
            some(bench.bench().view()).resume();
        } else {
            let row = row_of(&mut bench, "b.log", 51);
            bench.bench().go_to_entry(row);
        }
        fail_to_read(&mut bench, tab);
        let expected = if follows_again {
            (true, Some(offset(&text, 11)))
        } else {
            (false, Some(offset(&text, 51)))
        };
        assert_eq!(place(&mut bench, tab), expected);
        activate(&mut bench, timeline);
        must(holder.unlock());
    }
}

#[test]
fn two_tabs_of_a_file_that_cannot_be_read_both_stay_moved() {
    for first_shown in [0, 1] {
        let (mut bench, b, tab, text) = long();
        let second = some(must(bench.bench().session_mut().another_tab(tab)));
        let holder = missing_and_locked(&mut bench, tab);
        let timeline = some(bench.bench().session().active());
        activate(&mut bench, timeline);
        bench.frame();
        show(&mut bench, "a.log", 1);
        let tabs = [tab, second];
        for shown in [tabs[first_shown], tabs[1 - first_shown]] {
            fail_to_read(&mut bench, shown);
            assert_eq!(place(&mut bench, shown), (false, Some(offset(&text, 11))));
        }
        assert!(matches!(answer(&mut bench, b), MomentOutcome::Moved { .. }));
        must(holder.unlock());
    }
}

#[test]
fn a_source_that_does_not_open_again_is_not_said_to_be_open() {
    let (mut bench, b) = two();
    let tab = tabs_of(&mut bench, b)[0];
    show(&mut bench, "a.log", 1);
    bench.bench().session_mut().close(tab);
    wait_for(&mut bench, b, Freshness::Closed);
    must(fs::remove_file(bench.folder.join("b.log")));
    must(bench.bench().session_mut().reopen_closed());
    bench.wait("the file not to open", |bench| {
        let stage = bench.session().source(b).map(|one| one.stage());
        matches!(stage, Some(SourceStage::Failed { .. }))
    });
    bench.frames_for_a_while();
    assert_eq!(answer(&mut bench, b), MomentOutcome::NotOpen);
    show(&mut bench, "a.log", 1);
    bench.frames_for_a_while();
    assert_eq!(answer(&mut bench, b), MomentOutcome::NotOpen);
}

#[test]
fn a_source_opened_again_is_said_to_need_a_new_timeline() {
    for closed_before_the_move in [false, true] {
        let (mut bench, b) = two();
        let tab = tabs_of(&mut bench, b)[0];
        if !closed_before_the_move {
            show(&mut bench, "a.log", 1);
        }
        bench.bench().session_mut().close(tab);
        wait_for(&mut bench, b, Freshness::Closed);
        if closed_before_the_move {
            show(&mut bench, "a.log", 1);
        }
        assert_eq!(answer(&mut bench, b), MomentOutcome::Closed);
        must(bench.bench().session_mut().reopen_closed());
        bench.wait("the file to open", |bench| {
            let stage = bench.session().source(b).map(|one| one.stage());
            matches!(stage, Some(SourceStage::Open(_)))
        });
        bench.frame();
        assert_eq!(answer(&mut bench, b), MomentOutcome::Reopened);
    }
}

#[test]
fn a_source_that_grows_after_the_move_is_said_to_have_grown() {
    let mut bench = Bench::new();
    bench.log("a.log", &log([10]), text_in_utc());
    let b = bench.log("b.log", &log([10]), text_in_utc());
    let c = bench.log("c.log", "no time here\n", text_in_utc());
    bench.build();
    show(&mut bench, "a.log", 1);
    assert_eq!(answer(&mut bench, b), moved(0, Side::Same));
    bench.append("b.log", &log([20]));
    bench.append("c.log", "more\n");
    wait_for(&mut bench, b, Freshness::Grown);
    wait_for(&mut bench, c, Freshness::Grown);
    assert!(matches!(
        answer(&mut bench, b),
        MomentOutcome::Moved {
            has_grown: true,
            ..
        }
    ));
    assert!(matches!(
        answer(&mut bench, c),
        MomentOutcome::NoTimedEvents {
            has_grown: true,
            ..
        }
    ));
}

#[test]
fn a_view_shown_before_its_file_was_replaced_still_goes_to_the_line() {
    let (mut bench, b, tab, _) = long();
    let timeline = some(bench.bench().session().active());
    activate(&mut bench, tab);
    read_top(&mut bench, None);
    activate(&mut bench, timeline);
    bench.frame();
    let path = bench.folder.join("b.log");
    must(fs::rename(&path, path.with_extension("old")));
    let text = log(5..200);
    bench.write("b.log", &text);
    wait_for(&mut bench, b, Freshness::Replaced);
    bench.bench().build_timeline_now();
    bench.wait_for_end();
    show(&mut bench, "a.log", 1);
    activate(&mut bench, tab);
    read_top(&mut bench, Some(offset(&text, 6)));
}

#[test]
fn a_file_replaced_before_its_moved_view_is_shown_is_shown_from_its_start() {
    let (mut bench, b, tab, _) = long();
    show(&mut bench, "a.log", 1);
    let path = bench.folder.join("b.log");
    must(fs::rename(&path, path.with_extension("old")));
    bench.write("b.log", &log(5..200));
    wait_for(&mut bench, b, Freshness::Replaced);
    activate(&mut bench, tab);
    read_top(&mut bench, None);
    assert_eq!(some(bench.bench().view()).rows.top().offset.get(), 0);
}
