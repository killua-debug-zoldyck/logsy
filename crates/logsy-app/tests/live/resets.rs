use logsy_app::{Bookmarks, LiveSourceError, ScrollAnchor, Toggled};
use logsy_index::IndexError;
use logsy_io::{EncodingChoice, FollowEvent, ResetReason, resolve_encoding};
use logsy_model::{ByteOffset, ByteSpan, FileGeneration};

use crate::support::{Live, at, must};

const REASONS: [ResetReason; 3] = [
    ResetReason::Truncated,
    ResetReason::Replaced,
    ResetReason::Reopened,
];

#[test]
fn a_reset_while_paused_marks_the_anchor_stale_and_never_moves_it() {
    for reason in REASONS {
        let mut live = Live::with("one\ntwo\n");
        live.pause(at(0, 2, 4));
        live.reset(reason);
        live.append("new\n");
        let anchor = ScrollAnchor {
            position: at(0, 2, 4),
            stale: Some(reason),
        };
        assert_eq!(live.source.view().anchor(), Some(anchor));
        assert!(!live.source.view().is_following());
    }
}

#[test]
fn after_a_reset_every_line_of_the_new_file_is_new() {
    let mut live = Live::with("one\ntwo\n");
    live.pause(at(0, 2, 4));
    live.append("three\n");
    live.reset(ResetReason::Replaced);
    assert_eq!(live.source.view().new_lines(), 0);
    assert_eq!(live.latest(), None);
    live.append("a\nb\n");
    assert_eq!(live.source.view().new_lines(), 2);
    assert_eq!(live.latest(), Some((2, 2, false)));
}

#[test]
fn a_second_reset_keeps_the_reason_the_anchor_became_stale() {
    let mut live = Live::with("one\n");
    live.pause(at(0, 1, 0));
    live.reset(ResetReason::Truncated);
    live.reset(ResetReason::Replaced);
    let stale = live.source.view().anchor().and_then(|anchor| anchor.stale);
    assert_eq!(stale, Some(ResetReason::Truncated));
}

#[test]
fn resuming_after_a_reset_goes_to_the_latest_line_of_the_new_file() {
    let mut live = Live::with("one\ntwo\n");
    live.pause(at(0, 1, 0));
    live.reset(ResetReason::Truncated);
    assert_eq!(live.source.view_mut().resume(), None);

    live.pause_again_after_reset();
    let latest = live.source.view_mut().resume();
    assert_eq!(latest.map(|line| line.position), Some(at(1, 1, 0)));
}

impl Live {
    fn pause_again_after_reset(&mut self) {
        self.append("fresh\n");
        self.pause(at(1, 1, 0));
        assert_eq!(
            self.source.view().anchor().and_then(|anchor| anchor.stale),
            None
        );
    }
}

#[test]
fn a_reset_while_following_keeps_following() {
    let mut live = Live::with("one\ntwo\n");
    live.reset(ResetReason::Replaced);
    live.append("a\n");
    assert!(live.source.view().is_following());
    assert_eq!(live.latest(), Some((1, 0, false)));
    assert_eq!(live.source.view().generation(), FileGeneration::from_raw(1));
}

#[test]
fn a_reset_reaches_the_index_and_the_bookmarks() {
    let mut live = Live::with("one\ntwo\n");
    let marked = at(0, 2, 4);
    assert_eq!(must(live.bookmarks.toggle(marked)), Toggled::Added);
    live.reset(ResetReason::Truncated);
    let listed: Vec<_> = live.bookmarks.iter().collect();
    assert_eq!(listed.len(), 1);
    assert!(listed[0].stale && listed[0].bookmark == marked);
    assert_eq!(
        live.source.index().generation(),
        FileGeneration::from_raw(1)
    );
}

#[test]
fn bytes_of_an_older_generation_are_refused_and_change_nothing() {
    let mut live = Live::with("one\n");
    live.reset(ResetReason::Replaced);
    let late = FollowEvent::Appended {
        generation: FileGeneration::FIRST,
        span: must(ByteSpan::new(ByteOffset::new(4), ByteOffset::new(8))),
        bytes: b"two\n",
        held_back: 0,
    };
    let refused = live.source.apply(&late, &mut live.bookmarks);
    assert!(
        matches!(
            refused,
            Err(LiveSourceError::Index(IndexError::StaleGeneration { .. }))
        ),
        "{refused:?}"
    );
    assert_eq!(live.latest(), None);
}

#[test]
fn a_reset_the_bookmarks_refuse_changes_nothing() {
    let mut live = Live::with("one\n");
    let reset = FollowEvent::Reset {
        generation: FileGeneration::from_raw(1),
        reason: ResetReason::Replaced,
        encoding: resolve_encoding(EncodingChoice::Detect, b""),
    };
    // This source was never opened there.
    let mut without = Bookmarks::default();
    let refused = live.source.apply(&reset, &mut without);
    assert!(
        matches!(refused, Err(LiveSourceError::Bookmarks(_))),
        "{refused:?}"
    );
    assert_eq!(live.source.view().generation(), FileGeneration::FIRST);
    assert_eq!(live.source.index().generation(), FileGeneration::FIRST);
}
