use logsy_app::{FollowViewError, ScrollAnchor};
use logsy_model::{FileGeneration, SourceId};

use crate::support::{Live, SOURCE, at, must};

fn anchored(position: logsy_app::LinePosition) -> Option<ScrollAnchor> {
    Some(ScrollAnchor {
        position,
        stale: None,
    })
}

#[test]
fn appends_while_paused_change_only_the_count_of_new_lines() {
    let mut live = Live::with("one\ntwo\nthree\n");
    live.pause(at(0, 2, 4));
    assert!(!live.source.view().is_following());

    for (text, new_lines) in [("four\n", 1), ("five\nsix\n", 3), ("", 3)] {
        live.append(text);
        assert_eq!(live.source.view().new_lines(), new_lines);
        assert_eq!(live.source.view().anchor(), anchored(at(0, 2, 4)));
    }
}

#[test]
fn resuming_jumps_to_the_latest_line_and_forgets_the_anchor() {
    let mut live = Live::with("one\ntwo\n");
    live.pause(at(0, 1, 0));
    live.append("three\nfour");

    let latest = live.source.view_mut().resume();

    let latest = latest.map(|line| (line.position, line.partial));
    assert_eq!(latest, Some((at(0, 4, 14), true)));
    let view = live.source.view();
    assert!(view.is_following());
    assert_eq!(view.anchor(), None);
    assert_eq!(view.new_lines(), 0);
}

#[test]
fn a_partial_line_counts_once_when_it_begins() {
    let mut live = Live::with("one\ntw");
    live.pause(at(0, 1, 0));
    // The rest of a line that was already shown is not a new line.
    live.append("o\n");
    assert_eq!(live.source.view().new_lines(), 0);
    live.append("thr");
    assert_eq!(live.source.view().new_lines(), 1);
    live.append("ee\n");
    assert_eq!(live.source.view().new_lines(), 1);
}

#[test]
fn scrolling_while_paused_moves_the_anchor_and_keeps_the_count() {
    let mut live = Live::with("one\ntwo\n");
    live.pause(at(0, 2, 4));
    live.append("three\n");
    live.pause(at(0, 1, 0));
    assert_eq!(live.source.view().anchor(), anchored(at(0, 1, 0)));
    assert_eq!(live.source.view().new_lines(), 1);
}

#[test]
fn an_empty_source_can_be_paused_without_an_anchor() {
    let mut live = Live::new();
    must(live.source.view_mut().pause_at(None));
    live.append("one\n");
    let view = live.source.view();
    assert!(!view.is_following());
    assert_eq!(view.anchor(), None);
    assert_eq!(view.new_lines(), 1);
    assert_eq!(live.latest(), Some((1, 0, false)));
}

#[test]
fn an_anchor_of_another_generation_or_source_is_refused() {
    let mut live = Live::with("one\n");
    let refused = live.source.view_mut().pause_at(Some(at(1, 1, 0)));
    let expected = FollowViewError::StaleGeneration {
        given: FileGeneration::from_raw(1),
        current: FileGeneration::FIRST,
    };
    assert_eq!(refused, Err(expected));

    let mut elsewhere = at(0, 1, 0);
    elsewhere.source = SourceId::from_raw(9);
    let refused = live.source.view_mut().pause_at(Some(elsewhere));
    let expected = FollowViewError::OtherSource {
        given: elsewhere.source,
        expected: SOURCE,
    };
    assert_eq!(refused, Err(expected));
    assert!(live.source.view().is_following());
}
