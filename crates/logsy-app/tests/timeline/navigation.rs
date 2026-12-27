//! From a row to its line in the tab of its source.

use logsy_app::{Freshness, JumpNotice, RowSlot, TabContent, TabId};
use logsy_model::SourceId;

use crate::support::{Bench, json_line, must, some, text_in_utc, text_line};

/// Two logs; the trace in the second is far from both of its ends.
fn built() -> (Bench, TabId, SourceId, u64) {
    let mut bench = Bench::new();
    let first: String = (0..3).map(|at| text_line(at, "INFO", "a")).collect();
    bench.log("a.log", &first, text_in_utc());
    let before: String = (0..200).map(|at| text_line(at, "INFO", "b")).collect();
    let head = before.len() as u64;
    let after: String = (300..500).map(|at| text_line(at, "INFO", "b")).collect();
    let trace = text_line(250, "ERROR", "broke");
    let second = format!("{before}{trace}  at a.B\n{after}");
    let source = bench.log("b.log", &second, text_in_utc());
    let tab = bench.build();
    (bench, tab, source, head)
}

fn last_row(bench: &mut Bench) -> usize {
    bench.timeline().len() - 1
}

/// The row of the trace, which starts on line 201 of the second log.
fn trace_row(bench: &mut Bench) -> usize {
    let rows = bench.rows();
    some(
        rows.iter()
            .position(|row| *row == ("b.log".to_owned(), 201)),
    )
}

fn selected(bench: &mut Bench) -> Option<(SourceId, u64)> {
    let view = bench.bench().view()?;
    let selection = view.selection()?;
    assert!(!view.follow.is_following(), "it stays at the line");
    Some((view.source.id(), selection.start().get()))
}

#[test]
fn a_stack_trace_entry_leads_to_its_head_line_in_its_source() {
    let (mut bench, _, source, head) = built();
    let row = trace_row(&mut bench);
    bench.bench().go_to_entry(row);
    bench.wait("the line in view", |bench| {
        bench.view().is_some_and(|view| {
            let shown =
                view.rows.window().iter().any(
                    |slot| matches!(slot, RowSlot::Read { row, .. } if row.start().get() == head),
                );
            view.selection().is_some() && shown
        })
    });
    assert_eq!(selected(&mut bench), Some((source, head)));
    assert_eq!(bench.bench().take_jump_notice(), None);
}

/// Goes to the last row and expects to be told why not, without leaving the
/// timeline.
fn refused(bench: &mut Bench, timeline: TabId) -> JumpNotice {
    bench.bench().session_mut().activate(timeline);
    let row = last_row(bench);
    bench.bench().go_to_entry(row);
    bench.frame();
    assert_eq!(bench.bench().session().active(), Some(timeline));
    let notice = some(bench.bench().take_jump_notice());
    assert_eq!(bench.bench().take_jump_notice(), None, "once");
    notice
}

fn wait_for(bench: &mut Bench, source: SourceId, freshness: Freshness) {
    bench.wait("the change", |bench| {
        some(bench.timeline()).freshness(source) == freshness
    });
}

#[test]
fn a_rotated_source_makes_its_entries_stale_and_nothing_jumps() {
    let (mut bench, timeline, source, _) = built();
    let path = bench.folder.join("b.log");
    must(std::fs::rename(&path, path.with_extension("old")));
    bench.write("b.log", &text_line(0, "INFO", "new"));
    wait_for(&mut bench, source, Freshness::Replaced);
    let notice = refused(&mut bench, timeline);
    assert!(matches!(notice, JumpNotice::Stale(_)), "{notice:?}");
    assert!(notice.to_string().contains("build the timeline again"));
}

#[test]
fn a_truncated_source_is_stale() {
    let (mut bench, timeline, source, _) = built();
    bench.write("b.log", "x\n");
    wait_for(&mut bench, source, Freshness::Replaced);
    assert!(matches!(
        refused(&mut bench, timeline),
        JumpNotice::Stale(_)
    ));
}

#[test]
fn a_closed_source_is_not_jumped_to() {
    let (mut bench, timeline, source, _) = built();
    let tab = bench.bench().session().tabs()[1].id();
    bench.bench().session_mut().close(tab);
    wait_for(&mut bench, source, Freshness::Closed);
    assert_eq!(refused(&mut bench, timeline), JumpNotice::Closed);
}

#[test]
fn a_source_that_is_being_opened_again_is_not_jumped_to() {
    let (mut bench, _, _, _) = built();
    let tab = bench.bench().session().tabs()[1].id();
    bench.bench().session_mut().close(tab);
    let reopened = some(must(bench.bench().session_mut().reopen_closed()));
    // Not polled, so it is still opening.
    let row = last_row(&mut bench);
    bench.bench().go_to_entry(row);
    assert_eq!(bench.bench().take_jump_notice(), Some(JumpNotice::NotOpen));
    assert_eq!(bench.bench().session().active(), Some(reopened));
}

#[test]
fn a_row_that_is_not_there_does_nothing() {
    let (mut bench, timeline, _, _) = built();
    bench.bench().go_to_entry(100_000);
    bench.bench().set_timeline_at(100_000);
    assert_eq!(bench.bench().session().active(), Some(timeline));
    assert_eq!(bench.bench().take_jump_notice(), None);
}

fn at(bench: &mut Bench, tab: TabId) -> Option<String> {
    match some(bench.bench().session().tab(tab)).content() {
        TabContent::Timeline(timeline) => timeline.at.map(|at| at.to_string()),
        TabContent::Source(_) | TabContent::Metrics(_) => {
            panic!("not the timeline")
        }
    }
}

#[test]
fn the_time_at_the_top_is_kept_and_an_untimed_row_has_the_one_before() {
    let mut bench = Bench::new();
    let lines = format!(
        "{}{{\"level\":\"info\"}}\n{}",
        json_line(0, "info", "a"),
        json_line(20, "info", "c")
    );
    bench.log("a.jsonl", &lines, crate::support::json());
    let tab = bench.build();
    bench.bench().set_timeline_at(2);
    assert_eq!(at(&mut bench, tab).as_deref(), Some("2026-03-01T09:15:20Z"));
    bench.bench().set_timeline_at(1);
    assert_eq!(at(&mut bench, tab).as_deref(), Some("2026-03-01T09:15:00Z"));
}

#[test]
fn a_jump_that_waits_ends_when_its_tab_is_left() {
    let (mut bench, timeline, _, _) = built();
    let row = trace_row(&mut bench);
    // The tab has no rows yet, so the jump waits.
    bench.bench().go_to_entry(row);
    let log = some(bench.bench().session().active());
    bench.bench().session_mut().activate(timeline);
    bench.frames_for_a_while();
    bench.bench().session_mut().activate(log);
    bench.frames_for_a_while();
    assert_eq!(some(bench.bench().view()).selection(), None);
}
