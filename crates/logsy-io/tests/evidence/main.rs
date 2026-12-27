//! Whether a source is still what it was when evidence of it was taken
//!: the file's identity and its last bytes.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use logsy_io::{
    ByteDigest, EvidenceCheck, IdentityQuality, PositionedReader, ReadLimits, ResetReason,
    SourceEvidence,
};
use logsy_model::{ByteOffset, ByteSpan};

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

struct Log {
    folder: PathBuf,
    path: PathBuf,
}

impl Drop for Log {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Log {
    fn new(bytes: &[u8]) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-io-evidence-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&folder));
        let path = folder.join("app.log");
        must(fs::write(&path, bytes));
        Self { folder, path }
    }

    fn open(&self) -> PositionedReader {
        must(PositionedReader::open(&self.path, ReadLimits::default()))
    }

    fn evidence(&self) -> SourceEvidence {
        must(SourceEvidence::of(&self.open()))
    }

    fn append(&self, bytes: &[u8]) {
        let mut file = must(fs::OpenOptions::new().append(true).open(&self.path));
        must(file.write_all(bytes));
    }

    fn check(&self, evidence: &SourceEvidence) -> EvidenceCheck {
        must(evidence.check(&self.open()))
    }
}

fn exact(changed: Option<ResetReason>) -> EvidenceCheck {
    EvidenceCheck {
        changed,
        quality: IdentityQuality::Exact,
    }
}

/// The evidence without file IDs, as on a network share.
fn degraded(mut evidence: SourceEvidence) -> SourceEvidence {
    evidence.identity.id = None;
    evidence
}

#[test]
fn an_unchanged_or_grown_file_is_the_same() {
    for contents in [&b""[..], b"one\n", &b"0123456789".repeat(50)] {
        let log = Log::new(contents);
        let evidence = log.evidence();
        assert_eq!(log.check(&evidence), exact(None));
        log.append(b"more\n");
        assert_eq!(log.check(&evidence), exact(None));
    }
}

#[test]
fn a_shorter_file_was_truncated() {
    let log = Log::new(b"one\ntwo\n");
    let evidence = log.evidence();
    must(fs::write(&log.path, b"one\n"));
    assert_eq!(log.check(&evidence), exact(Some(ResetReason::Truncated)));
}

#[test]
fn a_file_rewritten_past_its_old_length_was_truncated() {
    let log = Log::new(b"one\ntwo\n");
    let evidence = log.evidence();
    must(fs::write(&log.path, b"other text, and longer\n"));
    assert_eq!(log.check(&evidence), exact(Some(ResetReason::Truncated)));
}

#[test]
fn another_file_with_the_same_bytes_is_a_replacement() {
    let log = Log::new(b"one\ntwo\n");
    let evidence = log.evidence();
    must(fs::rename(&log.path, log.folder.join("app.log.1")));
    must(fs::write(&log.path, b"one\ntwo\n"));
    assert_eq!(log.check(&evidence), exact(Some(ResetReason::Replaced)));
}

#[test]
fn without_file_ids_the_answer_is_the_same_but_degraded() {
    let log = Log::new(b"one\ntwo\n");
    let evidence = degraded(log.evidence());
    log.append(b"three\n");
    let check = log.check(&evidence);
    assert_eq!(check.changed, None);
    assert_eq!(check.quality, IdentityQuality::Degraded);

    must(fs::write(&log.path, b"one\n"));
    let check = log.check(&evidence);
    assert_eq!(check.changed, Some(ResetReason::Truncated));
    assert_eq!(check.quality, IdentityQuality::Degraded);
}

#[test]
fn without_file_ids_times_tell_a_replacement() {
    let log = Log::new(b"one\ntwo\n");
    let earlier = Duration::from_secs(60);
    let mut created = degraded(log.evidence());
    created.identity.snapshot.created = created
        .identity
        .snapshot
        .created
        .and_then(|time| time.checked_sub(earlier));
    let mut written = degraded(log.evidence());
    written.identity.snapshot.modified = written
        .identity
        .snapshot
        .modified
        .and_then(|time| time.checked_add(earlier));
    for evidence in [created, written] {
        let check = log.check(&evidence);
        assert_eq!(check.changed, Some(ResetReason::Replaced), "{evidence:?}");
    }
}

#[test]
fn without_file_ids_a_later_write_is_the_same_file() {
    let log = Log::new(b"one\ntwo\n");
    let mut evidence = degraded(log.evidence());
    let modified = &mut evidence.identity.snapshot.modified;
    *modified = modified.and_then(|time| time.checked_sub(Duration::from_secs(60)));
    assert_eq!(log.check(&evidence).changed, None);
}

#[test]
fn evidence_of_a_frozen_reader_ends_where_the_reader_does() {
    let log = Log::new(b"one\ntwo\n");
    let frozen = must(log.open().frozen());
    log.append(b"three\n");
    let evidence = must(SourceEvidence::of(&frozen));
    assert_eq!(evidence.tail.span.end().get(), 8);
    assert_eq!(must(evidence.check(&frozen)), exact(None));
}

#[test]
fn a_small_read_limit_gives_comparable_evidence() {
    let log = Log::new(&b"0123456789".repeat(20));
    let small = must(PositionedReader::open(&log.path, must(ReadLimits::new(7))));
    let evidence = must(SourceEvidence::of(&small));
    assert_eq!(evidence, log.evidence());
    assert_eq!(must(evidence.check(&small)), exact(None));
}

#[test]
fn the_digest_is_fnv_1a_and_never_changes() {
    // Published test vectors. Digests are stored, so this must hold in every
    // later version of Logsy.
    let log = Log::new(b"foobar");
    let reader = log.open();
    for (len, expected) in [
        (0, 0xcbf2_9ce4_8422_2325_u64),
        (1, 0xaf63_db4c_8601_ead9),
        (6, 0x8594_4171_f739_67e8),
    ] {
        let span = must(ByteSpan::new(ByteOffset::new(0), ByteOffset::new(len)));
        let digest = must(ByteDigest::of(&reader, span));
        assert_eq!(
            digest,
            Some(ByteDigest {
                span,
                value: expected
            })
        );
    }
}

#[test]
fn a_digest_of_missing_bytes_is_none() {
    let log = Log::new(b"foo");
    let span = must(ByteSpan::new(ByteOffset::new(1), ByteOffset::new(4)));
    assert_eq!(must(ByteDigest::of(&log.open(), span)), None);
}
