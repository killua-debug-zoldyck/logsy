//! Bookmarks and notes through a workspace file, and what becomes of them
//! when their log changed meanwhile.

use std::fs::{self, OpenOptions};
use std::io::Write;

use logsy_app::{
    Bookmark, BookmarkError, BookmarkLimit, Bookmarks, LinePosition, Marked, ReopenedSource,
    mark_digest, restore_bookmarks, saved_bookmarks,
};
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{
    ByteOffset, ByteSpan, CancellationToken, EventRef, LineRange, Provenance, SourceId,
};
use logsy_workspace::{SavedInvestigation, SavedSource, Workspace};

use crate::support::{Folder, generation, must, restore};

const BEFORE: SourceId = SourceId::from_raw(3);
const AFTER: SourceId = SourceId::from_raw(88);
const LOG: &str = "one\r\ntwo\r\n  at three\r\nfour\r\n";

fn line(source: SourceId, number: u64, offset: u64) -> Bookmark {
    LinePosition {
        source,
        generation: generation(4),
        line: number,
        offset: ByteOffset::new(offset),
    }
}

/// Line 4.
fn four(source: SourceId) -> Bookmark {
    line(source, 4, LOG.find("four").unwrap_or_default() as u64)
}

/// The event of lines 2 and 3.
fn event(source: SourceId) -> EventRef {
    let start = LOG.find("two").unwrap_or_default() as u64;
    let end = LOG.find("\r\nfour").unwrap_or_default() as u64;
    let span = must(ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)));
    EventRef::new(
        Provenance::new(source, generation(4), span),
        must(LineRange::new(2, 2)),
    )
}

/// A log with a bookmark on its last line, one on an event, a stale one and
/// notes, saved to a workspace and read back.
pub(super) fn investigation(folder: &Folder) -> SavedInvestigation {
    let source = folder.saved("app.log", LOG);
    let mut bookmarks = Bookmarks::default();
    must(bookmarks.open_source(BEFORE, generation(2)));
    let stale = LinePosition {
        generation: generation(2),
        ..line(BEFORE, 7, 700)
    };
    must(bookmarks.toggle(stale));
    must(bookmarks.annotate(stale, "before the rotation"));
    must(bookmarks.generation_changed(BEFORE, generation(4)));
    must(bookmarks.toggle(four(BEFORE)));
    must(bookmarks.toggle(event(BEFORE)));
    must(bookmarks.annotate(event(BEFORE), "the cause\n東京"));
    take_evidence(&mut bookmarks, &source);

    let path = folder.0.join("incident.logsy");
    let investigation = SavedInvestigation {
        sources: vec![source],
        bookmarks: saved_bookmarks(&bookmarks, &[BEFORE]),
        ..SavedInvestigation::default()
    };
    must(must(Workspace::create(&path)).save_investigation(&investigation));
    let loaded = must(must(Workspace::open(&path)).investigation());
    assert_eq!(loaded, investigation);
    loaded
}

/// Takes a digest for every bookmark that needs one, as a worker does before
/// saving.
fn take_evidence(bookmarks: &mut Bookmarks, source: &SavedSource) {
    let reader = must(PositionedReader::open(&source.path, ReadLimits::default()));
    let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
    let wanted = bookmarks.without_evidence(BEFORE);
    assert_eq!(wanted.len(), 2, "the stale one cannot be read any more");
    for marked in wanted {
        let digest = must(mark_digest(&reader, encoding, marked));
        bookmarks.evidence_taken(marked, must(digest.ok_or("the bytes are there")));
    }
    assert!(bookmarks.without_evidence(BEFORE).is_empty());
}

/// The bookmarks of `saved`, restored with its reopened source.
fn restored(saved: &SavedInvestigation, reopened: Option<&ReopenedSource>) -> Bookmarks {
    let never = CancellationToken::new();
    let marks = must(restore_bookmarks(saved, 0, AFTER, reopened, &never));
    let marks = must(marks.ok_or("nothing cancelled it"));
    let now = reopened.map_or(saved.sources[0].generation, |source| source.generation);
    let mut bookmarks = Bookmarks::default();
    must(bookmarks.restore_source(AFTER, now, marks));
    bookmarks
}

/// Line, stale, unverified and note of every bookmark.
fn listed(bookmarks: &Bookmarks) -> Vec<(u64, bool, bool, Option<&str>)> {
    bookmarks
        .iter()
        .map(|one| (one.bookmark.line, one.stale, one.unverified, one.annotation))
        .collect()
}

const OLD: (u64, bool, bool, Option<&str>) = (7, true, false, Some("before the rotation"));
const CAUSE: Option<&str> = Some("the cause\n東京");

fn all_stale() -> Vec<(u64, bool, bool, Option<&'static str>)> {
    vec![OLD, (2, true, false, CAUSE), (4, true, false, None)]
}

#[test]
fn bookmarks_of_an_unchanged_log_hold() {
    let folder = Folder::new();
    let saved = investigation(&folder);
    let bookmarks = restored(&saved, Some(&restore(&saved.sources[0])));
    let expected = [OLD, (2, false, false, CAUSE), (4, false, false, None)];
    assert_eq!(listed(&bookmarks), expected);
    let marked: Vec<_> = bookmarks.iter().map(|one| one.marked).collect();
    assert_eq!(marked[1], Marked::Event(event(AFTER)));
    assert_eq!(marked[2], Marked::Line(four(AFTER)));
    assert_eq!(bookmarks.next_after(AFTER, 2), Some(four(AFTER)));
    // Saving them again gives the same.
    assert_eq!(saved_bookmarks(&bookmarks, &[AFTER]), saved.bookmarks);
}

#[test]
fn a_log_that_grew_keeps_its_bookmarks_also_without_file_ids() {
    let folder = Folder::new();
    let mut saved = investigation(&folder);
    let path = &saved.sources[0].path;
    let mut file = must(OpenOptions::new().append(true).open(path));
    must(file.write_all(b"five\r\nsix\r\n"));
    drop(file);
    let expected = [OLD, (2, false, false, CAUSE), (4, false, false, None)];
    for degraded in [false, true] {
        if degraded {
            without_file_id(&mut saved);
        }
        let bookmarks = restored(&saved, Some(&restore(&saved.sources[0])));
        assert_eq!(listed(&bookmarks), expected, "degraded: {degraded}");
    }
}

/// As on a network share, which has no reliable file IDs.
fn without_file_id(saved: &mut SavedInvestigation) {
    if let Some(evidence) = &mut saved.sources[0].evidence {
        evidence.identity.id = None;
    }
}

#[test]
fn a_log_that_was_truncated_replaced_or_rewritten_makes_them_stale() {
    // Shorter; other text, longer; and another file with the very same text.
    for (text, replace) in [
        ("one\r\n", false),
        (
            "another text, which is longer than the first one was\r\n",
            false,
        ),
        (LOG, true),
    ] {
        for degraded in [false, true] {
            let folder = Folder::new();
            let mut saved = investigation(&folder);
            let path = saved.sources[0].path.clone();
            if replace {
                must(fs::rename(&path, folder.0.join("app.log.1")));
            }
            must(fs::write(&path, text));
            if degraded {
                without_file_id(&mut saved);
                if replace {
                    // NTFS gives a file created under a name freed just now
                    // the old creation time, so only the time tells.
                    set_created_earlier(&mut saved);
                }
            }
            let bookmarks = restored(&saved, Some(&restore(&saved.sources[0])));
            assert_eq!(listed(&bookmarks), all_stale(), "{text:?} {degraded}");
            assert_eq!(bookmarks.next_after(AFTER, 0), None);
            // They are kept exactly as they were.
            assert_eq!(saved_bookmarks(&bookmarks, &[AFTER]), saved.bookmarks);
        }
    }
}

fn set_created_earlier(saved: &mut SavedInvestigation) {
    if let Some(evidence) = &mut saved.sources[0].evidence {
        let created = &mut evidence.identity.snapshot.created;
        *created = created.and_then(|time| time.checked_sub(std::time::Duration::from_secs(60)));
    }
}

#[test]
fn bytes_changed_in_the_middle_make_only_their_bookmark_stale() {
    let folder = Folder::new();
    let saved = investigation(&folder);
    // Same file, same length, same last bytes beyond the 64 that the source's
    // evidence looks at.
    let path = &saved.sources[0].path;
    let filler = "x".repeat(100);
    let long = format!("{LOG}{filler}\r\n");
    must(fs::write(path, &long));
    let mut saved = saved;
    let reader = must(PositionedReader::open(
        &saved.sources[0].path,
        ReadLimits::default(),
    ));
    saved.sources[0].evidence = Some(must(logsy_io::SourceEvidence::of(&reader)));
    must(fs::write(
        &saved.sources[0].path,
        long.replace("two", "TWO"),
    ));

    let bookmarks = restored(&saved, Some(&restore(&saved.sources[0])));
    let expected = [OLD, (2, true, false, CAUSE), (4, false, false, None)];
    assert_eq!(listed(&bookmarks), expected);
    // Navigation does not stop there, and it stays stale when saved again.
    assert_eq!(bookmarks.next_after(AFTER, 1), Some(four(AFTER)));
    assert_eq!(bookmarks.previous_before(AFTER, 4), None);
    saved.bookmarks = saved_bookmarks(&bookmarks, &[AFTER]);
    assert!(saved.bookmarks[1].rewritten);
    must(fs::write(&saved.sources[0].path, &long));
    let again = restored(&saved, Some(&restore(&saved.sources[0])));
    assert_eq!(listed(&again), expected);
}

#[test]
fn bookmarks_of_a_log_that_cannot_be_opened_are_kept_as_unverified() {
    let folder = Folder::new();
    let saved = investigation(&folder);
    must(fs::remove_file(&saved.sources[0].path));
    let bookmarks = restored(&saved, None);
    let expected = [OLD, (2, false, true, CAUSE), (4, false, true, None)];
    assert_eq!(listed(&bookmarks), expected);
    assert_eq!(bookmarks.next_after(AFTER, 0), None);
    // Saving now loses nothing.
    assert_eq!(saved_bookmarks(&bookmarks, &[AFTER]), saved.bookmarks);
}

#[test]
fn a_rotation_after_restoring_makes_them_stale_as_in_any_session() {
    let folder = Folder::new();
    let saved = investigation(&folder);
    let mut bookmarks = restored(&saved, Some(&restore(&saved.sources[0])));
    must(bookmarks.generation_changed(AFTER, generation(5)));
    assert_eq!(listed(&bookmarks), all_stale());
}

#[test]
fn restored_bookmarks_count_towards_the_limit_and_none_is_dropped() {
    let folder = Folder::new();
    let saved = investigation(&folder);
    let reopened = restore(&saved.sources[0]);
    let never = CancellationToken::new();
    let marks = must(restore_bookmarks(&saved, 0, AFTER, Some(&reopened), &never));
    let mut bookmarks = Bookmarks::new(must(BookmarkLimit::new(2)));
    let marks = must(marks.ok_or("nothing cancelled it"));
    must(bookmarks.restore_source(AFTER, reopened.generation, marks));
    assert_eq!(bookmarks.len(), 3);
    let refused = bookmarks.toggle(line(AFTER, 1, 0));
    assert_eq!(refused, Err(BookmarkError::TooMany { max: 2 }));
    bookmarks.close_source(AFTER);
    assert!(bookmarks.is_empty());
}

#[test]
fn only_the_bookmarks_of_the_source_are_restored() {
    let folder = Folder::new();
    let mut saved = investigation(&folder);
    saved.sources.push(folder.saved("other.log", "x\n"));
    let mut other = saved.bookmarks[2].clone();
    other.source = 1;
    saved.bookmarks.push(other);
    let never = CancellationToken::new();
    let marks = must(restore_bookmarks(&saved, 1, AFTER, None, &never));
    assert_eq!(marks.map(|marks| marks.len()), Some(1));
}

#[test]
fn a_cancelled_restore_gives_no_bookmarks() {
    let folder = Folder::new();
    let saved = investigation(&folder);
    let reopened = restore(&saved.sources[0]);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let marks = must(restore_bookmarks(
        &saved,
        0,
        AFTER,
        Some(&reopened),
        &cancel,
    ));
    assert!(marks.is_none());
}

#[test]
fn a_digest_covers_the_first_bytes_of_what_is_marked() {
    let folder = Folder::new();
    let long = format!("{}\nshort\npartial", "x".repeat(5_000));
    let source = folder.saved("app.log", &long);
    let reader = must(PositionedReader::open(&source.path, ReadLimits::default()));
    let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
    let digest_of = |marked: Marked| must(mark_digest(&reader, encoding, marked));
    let span = |number, offset| {
        let digest = digest_of(Marked::Line(line(BEFORE, number, offset)));
        digest.map(|digest| (digest.span.start().get(), digest.span.end().get()))
    };
    assert_eq!(span(1, 0), Some((0, 1_024)));
    assert_eq!(span(2, 5_001), Some((5_001, 5_007)), "with its terminator");
    assert_eq!(
        span(3, 5_007),
        Some((5_007, 5_014)),
        "as far as it is written"
    );
    assert_eq!(span(4, 6_000), None, "beyond the end");

    let event = |start, end| {
        let span = must(ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end)));
        let provenance = Provenance::new(BEFORE, generation(4), span);
        let lines = must(LineRange::new(1, 2));
        digest_of(Marked::Event(EventRef::new(provenance, lines))).map(|one| one.span.len())
    };
    assert_eq!(event(0, 5_006), Some(1_024));
    assert_eq!(event(5_001, 5_006), Some(5));
    assert_eq!(event(5_010, 6_000), None);
}
