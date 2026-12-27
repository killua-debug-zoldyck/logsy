use std::fs;

use logsy_app::{
    Bookmarks, LinePosition, LiveSource, ScrollAnchor, Selection, restored_selection,
    saved_source_view,
};
use logsy_index::CheckpointInterval;
use logsy_io::{EncodingChoice, FollowEvent, FollowedSource, ResetReason};
use logsy_model::{ByteOffset, SourceId};
use logsy_workspace::{SavedInvestigation, SavedSource, SavedSourceView, SavedTab, Workspace};

use crate::support::{Folder, generation, must, restore};

/// The identifiers of the two sessions, which have nothing to do with each
/// other.
const BEFORE: SourceId = SourceId::from_raw(3);
const AFTER: SourceId = SourceId::from_raw(88);

fn line(source: SourceId, raw: u32, line: u64, offset: u64) -> LinePosition {
    LinePosition {
        source,
        generation: generation(raw),
        line,
        offset: ByteOffset::new(offset),
    }
}

/// Reads everything there is.
fn follow(live: &mut LiveSource, bookmarks: &mut Bookmarks, followed: &mut FollowedSource) {
    loop {
        let event = must(followed.poll());
        if matches!(event, FollowEvent::Idle { .. }) {
            return;
        }
        must(live.apply(&event, bookmarks));
    }
}

/// `saved`, open again as [`AFTER`], with its view and everything read.
fn reopen(saved: &SavedSource, view: &SavedSourceView) -> LiveSource {
    let reopened = restore(saved);
    let mut live = LiveSource::restored(
        AFTER,
        reopened.generation,
        CheckpointInterval::default(),
        reopened.source.encoding,
        view,
        reopened.changed,
    );
    let mut bookmarks = Bookmarks::default();
    must(bookmarks.open_source(AFTER, reopened.generation));
    let mut followed = must(FollowedSource::resume(
        reopened.source.reader,
        saved.encoding,
        reopened.generation,
    ));
    follow(&mut live, &mut bookmarks, &mut followed);
    live
}

/// A source at generation 4, and what its tab shows: paused at line 2 of
/// three, with `selected` bytes selected.
pub(super) fn paused(
    folder: &Folder,
    selected: Option<(u64, u64)>,
) -> (SavedSource, SavedSourceView) {
    let saved = folder.saved("app.log", "one\ntwo\nthree\n");
    let reopened = restore(&saved);
    let mut live = LiveSource::new(
        BEFORE,
        reopened.generation,
        CheckpointInterval::default(),
        reopened.source.encoding,
    );
    let mut bookmarks = Bookmarks::default();
    must(bookmarks.open_source(BEFORE, reopened.generation));
    let mut followed = must(FollowedSource::resume(
        reopened.source.reader,
        EncodingChoice::Detect,
        reopened.generation,
    ));
    follow(&mut live, &mut bookmarks, &mut followed);
    must(live.view_mut().pause_at(Some(line(BEFORE, 4, 2, 4))));
    let selection = selected.map(|(anchor, active)| {
        let (anchor, active) = (ByteOffset::new(anchor), ByteOffset::new(active));
        Selection::new(BEFORE, generation(4), anchor, active)
    });
    (saved, saved_source_view(live.view(), selection.as_ref()))
}

#[test]
fn a_paused_view_comes_back_through_a_workspace_file() {
    let folder = Folder::new();
    let (source, view) = paused(&folder, Some((9, 2)));
    let path = folder.0.join("incident.logsy");
    let investigation = SavedInvestigation {
        sources: vec![source],
        tabs: vec![SavedTab::Source { source: 0, view }],
        active_tab: Some(0),
        ..SavedInvestigation::default()
    };
    must(must(Workspace::create(&path)).save_investigation(&investigation));
    let loaded = must(must(Workspace::open(&path)).investigation());
    let SavedTab::Source { view, .. } = &loaded.tabs[0] else {
        panic!("a source tab");
    };

    let live = reopen(&loaded.sources[0], view);

    let anchor = ScrollAnchor {
        position: line(AFTER, 4, 2, 4),
        stale: None,
    };
    assert_eq!(live.view().anchor(), Some(anchor));
    assert_eq!(live.view().new_lines(), 0);
    let selection = must(restored_selection(view, AFTER).ok_or("a selection"));
    assert_eq!(selection.source(), AFTER);
    assert_eq!(selection.anchor(), ByteOffset::new(9));
    assert_eq!(selection.active(), ByteOffset::new(2));
    // Saving again gives the same.
    assert_eq!(saved_source_view(live.view(), Some(&selection)), *view);
}

#[test]
fn lines_appended_while_logsy_was_closed_are_new() {
    let folder = Folder::new();
    let (source, view) = paused(&folder, None);
    let mut text = must(fs::read_to_string(&source.path));
    text.push_str("four\nfive\n");
    must(fs::write(&source.path, text));
    let live = reopen(&source, &view);
    assert_eq!(live.view().new_lines(), 2);
    assert_eq!(live.view().anchor().and_then(|anchor| anchor.stale), None);
}

#[test]
fn places_in_a_changed_file_come_back_stale() {
    let folder = Folder::new();
    let (source, view) = paused(&folder, Some((0, 3)));
    must(fs::write(&source.path, "new\n"));
    let live = reopen(&source, &view);
    let anchor = ScrollAnchor {
        position: line(AFTER, 4, 2, 4),
        stale: Some(ResetReason::Truncated),
    };
    assert_eq!(live.view().anchor(), Some(anchor));
    assert_eq!(live.view().generation(), generation(5));
    assert_eq!(live.view().new_lines(), 1, "every line of the new file");
    let selection = must(restored_selection(&view, AFTER).ok_or("a selection"));
    assert_ne!(selection.generation(), live.view().generation());
}

#[test]
fn an_anchor_that_was_stale_already_keeps_its_first_reason() {
    let folder = Folder::new();
    let (source, mut view) = paused(&folder, None);
    if let Some(pause) = &mut view.paused {
        pause.stale = Some(ResetReason::Replaced);
        if let Some(anchor) = &mut pause.anchor {
            anchor.generation = generation(2);
        }
    }
    must(fs::write(&source.path, "new\n"));
    let stale = |live: &LiveSource| live.view().anchor().and_then(|anchor| anchor.stale);
    assert_eq!(stale(&reopen(&source, &view)), Some(ResetReason::Replaced));
    // A file that claims a place in an older generation is not believed.
    if let Some(pause) = &mut view.paused {
        pause.stale = None;
    }
    let unchanged = folder.saved("app.log", "one\n");
    assert_eq!(
        stale(&reopen(&unchanged, &view)),
        Some(ResetReason::Reopened)
    );
}

#[test]
fn a_following_view_follows_again() {
    let folder = Folder::new();
    let source = folder.saved("app.log", "one\ntwo\n");
    let live = reopen(&source, &SavedSourceView::default());
    assert!(live.view().is_following());
    let latest = live.view().latest().map(|latest| latest.position.line);
    assert_eq!(latest, Some(2));
    assert_eq!(
        saved_source_view(live.view(), None),
        SavedSourceView::default()
    );
}
