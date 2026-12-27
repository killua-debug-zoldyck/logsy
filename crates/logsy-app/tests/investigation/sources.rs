use std::fs::{self, OpenOptions};
use std::io::Write;

use logsy_app::{ReopenOutcome, restore_source};
use logsy_io::{
    EncodingChoice, IdentityQuality, OpenFailure, ReadError, ReadLimits, ResetReason,
    SourceEncoding,
};
use logsy_model::CancellationToken;

use crate::support::{DenyReading, Folder, generation, restore, try_restore};

#[test]
fn each_saved_source_answers_for_itself() {
    let folder = Folder::new();
    let same = folder.saved("same.log", "one\n");
    let grown = folder.saved("grown.log", "one\n");
    let truncated = folder.saved("truncated.log", "one\ntwo\n");
    let replaced = folder.saved("replaced.log", "one\n");
    let missing = folder.saved("missing.log", "one\n");
    let denied = folder.saved("denied.log", "one\n");

    let mut append = OpenOptions::new()
        .append(true)
        .open(&grown.path)
        .expect("append");
    append.write_all(b"two\n").expect("append");
    drop(append);
    fs::write(&truncated.path, "x\n").expect("truncate");
    fs::rename(&replaced.path, folder.0.join("replaced.log.1")).expect("rename");
    fs::write(&replaced.path, "one\n").expect("replace");
    fs::remove_file(&missing.path).expect("remove");
    let deny = DenyReading::new(&denied.path);

    for (saved, at, changed) in [
        (&same, 4, None),
        (&grown, 4, None),
        (&truncated, 5, Some(ResetReason::Truncated)),
        (&replaced, 5, Some(ResetReason::Replaced)),
    ] {
        let restored = restore(saved);
        assert_eq!(restored.generation, generation(at), "{}", saved.label);
        assert_eq!(restored.changed, changed, "{}", saved.label);
        assert_eq!(restored.quality, Some(IdentityQuality::Exact));
        assert_eq!(restored.source.reader.path(), saved.path);
    }
    for (saved, expected) in [
        (&missing, OpenFailure::NotFound),
        (&denied, OpenFailure::AccessDenied),
    ] {
        let error = try_restore(saved).expect_err("not readable");
        assert!(
            matches!(&error, ReadError::Open { reason, .. } if *reason == expected),
            "{error}"
        );
    }
    drop(deny);
}

#[test]
fn a_source_saved_without_evidence_counts_as_changed() {
    let folder = Folder::new();
    let mut saved = folder.saved("app.log", "one\n");
    saved.evidence = None;
    let restored = restore(&saved);
    assert_eq!(restored.generation, generation(5));
    assert_eq!(restored.changed, Some(ResetReason::Reopened));
    assert_eq!(restored.quality, None);
}

#[test]
fn the_saved_encoding_is_used() {
    let folder = Folder::new();
    let mut saved = folder.saved("app.log", "a\0\n\0");
    saved.encoding = EncodingChoice::Override(SourceEncoding::Utf16Le);
    let encoding = restore(&saved).source.encoding;
    assert_eq!(encoding.encoding, SourceEncoding::Utf16Le);
}

#[test]
fn a_cancelled_restore_opens_nothing() {
    let folder = Folder::new();
    let saved = folder.saved("app.log", "one\n");
    let cancel = CancellationToken::new();
    cancel.cancel();
    let outcome = restore_source(&saved, ReadLimits::default(), &cancel);
    assert!(
        matches!(outcome, Ok(ReopenOutcome::Cancelled)),
        "{outcome:?}"
    );
}
