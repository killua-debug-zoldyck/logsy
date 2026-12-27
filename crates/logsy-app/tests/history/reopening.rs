use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use logsy_app::{ReopenOutcome, ReopenedSource, SessionHistory, reopen_source};
use logsy_io::{
    EncodingChoice, FollowEvent, FollowedSource, IdentityQuality, PositionedReader, ReadLimits,
    ResetReason, SourceEncoding, SourceEvidence,
};
use logsy_model::CancellationToken;

use crate::support::{A, Folder, generation, must};

/// A history in which `path` was open, at generation 2, and is now closed.
fn closed(path: &Path) -> SessionHistory {
    let mut history = SessionHistory::default();
    let choice = EncodingChoice::Detect;
    must(history.opened(A, path, choice, generation(0)));
    let reader = must(PositionedReader::open(path, ReadLimits::default()));
    must(history.closed(A, generation(2)));
    must(history.evidence_taken(A, must(SourceEvidence::of(&reader))));
    history
}

fn reopen(history: &SessionHistory) -> ReopenedSource {
    let entry = must(history.entry(A).ok_or("A is listed"));
    let never = CancellationToken::new();
    match must(reopen_source(entry, ReadLimits::default(), &never)) {
        ReopenOutcome::Reopened(source) => source,
        ReopenOutcome::Cancelled => panic!("nothing cancelled it"),
    }
}

#[test]
fn an_unchanged_or_grown_file_keeps_its_generation() {
    let folder = Folder::new();
    let path = folder.file("app.log", "one\n");
    let history = closed(&path);
    assert_eq!(reopen(&history).generation, generation(2));

    let mut file = must(OpenOptions::new().append(true).open(&path));
    must(file.write_all(b"two\n"));
    drop(file);
    let reopened = reopen(&history);
    assert_eq!(reopened.generation, generation(2));
    assert_eq!(reopened.changed, None);
    assert_eq!(reopened.quality, Some(IdentityQuality::Exact));
    assert_eq!(must(reopened.source.reader.current_len()), 8);
}

#[test]
fn a_changed_file_starts_the_next_generation() {
    let folder = Folder::new();
    for (rename, reason) in [
        (false, ResetReason::Truncated),
        (true, ResetReason::Replaced),
    ] {
        let path = folder.file("app.log", "one\ntwo\n");
        let history = closed(&path);
        if rename {
            must(fs::rename(&path, folder.0.join("app.log.1")));
        }
        must(fs::write(&path, "new\n"));
        let reopened = reopen(&history);
        assert_eq!(reopened.generation, generation(3));
        assert_eq!(reopened.changed, Some(reason));
    }
}

#[test]
fn without_evidence_the_file_counts_as_changed() {
    let folder = Folder::new();
    let path = folder.file("app.log", "one\n");
    let mut history = SessionHistory::default();
    must(history.opened(A, &path, EncodingChoice::Detect, generation(0)));
    must(history.closed(A, generation(0)));
    let reopened = reopen(&history);
    assert_eq!(reopened.generation, generation(1));
    assert_eq!(reopened.changed, Some(ResetReason::Reopened));
    assert_eq!(reopened.quality, None);
}

#[test]
fn a_degraded_identity_is_reported() {
    let folder = Folder::new();
    let path = folder.file("app.log", "one\n");
    let mut history = SessionHistory::default();
    must(history.opened(A, &path, EncodingChoice::Detect, generation(0)));
    let reader = must(PositionedReader::open(&path, ReadLimits::default()));
    let mut evidence = must(SourceEvidence::of(&reader));
    // As on a network share, which has no reliable file IDs.
    evidence.identity.id = None;
    must(history.closed(A, generation(0)));
    must(history.evidence_taken(A, evidence));
    let reopened = reopen(&history);
    assert_eq!(reopened.generation, generation(0));
    assert_eq!(reopened.quality, Some(IdentityQuality::Degraded));
}

#[test]
fn the_chosen_encoding_is_kept() {
    let folder = Folder::new();
    let path = folder.file("app.log", "a\0\n\0");
    let choice = EncodingChoice::Override(SourceEncoding::Utf16Le);
    let mut history = SessionHistory::default();
    must(history.opened(A, &path, choice, generation(0)));
    must(history.closed(A, generation(0)));
    let encoding = reopen(&history).source.encoding;
    assert_eq!(encoding.encoding, SourceEncoding::Utf16Le);
}

#[test]
fn a_reopened_source_is_followed_from_its_generation() {
    let folder = Folder::new();
    let path = folder.file("app.log", "one\n");
    let reopened = reopen(&closed(&path));
    let mut followed = must(FollowedSource::resume(
        reopened.source.reader,
        EncodingChoice::Detect,
        reopened.generation,
    ));
    assert_eq!(followed.generation(), generation(2));
    let delivered = matches!(
        must(followed.poll()),
        FollowEvent::Appended { generation: at, bytes: b"one\n", .. } if at == generation(2)
    );
    assert!(delivered);
    must(fs::write(&path, "x\n"));
    let reset = matches!(
        must(followed.poll()),
        FollowEvent::Reset { generation: at, .. } if at == generation(3)
    );
    assert!(reset);
}

#[test]
fn a_missing_file_and_an_open_source_are_errors_that_change_nothing() {
    let folder = Folder::new();
    let path = folder.file("app.log", "one\n");
    let history = closed(&path);
    must(fs::remove_file(&path));
    let entry = must(history.entry(A).ok_or("A is listed"));
    let never = CancellationToken::new();
    assert!(reopen_source(entry, ReadLimits::default(), &never).is_err());
    assert_eq!(history.iter().count(), 1);
}

#[test]
fn a_cancelled_reopen_opens_nothing() {
    let folder = Folder::new();
    let path = folder.file("app.log", "one\n");
    let history = closed(&path);
    let entry = must(history.entry(A).ok_or("A is listed"));
    let cancel = CancellationToken::new();
    cancel.cancel();
    let outcome = must(reopen_source(entry, ReadLimits::default(), &cancel));
    assert!(matches!(outcome, ReopenOutcome::Cancelled));
}
