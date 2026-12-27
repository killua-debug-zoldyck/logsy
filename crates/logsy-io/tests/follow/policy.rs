//! The reopen/reset policy: what a follower does when its source grows,
//! shrinks, is rewritten, rotated, replaced or disappears.

use logsy_io::{FollowEvent, IdentityQuality, ResetReason, SourceEncoding};

use crate::support::{
    Seen, TempDir, append, follow, generation, must, poll_until_idle, truncate_and_write, write,
};

#[test]
fn appended_bytes_belong_to_the_first_generation() {
    let dir = TempDir::new("append");
    let path = dir.path("app.log");
    write(&path, b"one\n");
    let mut source = follow(&path);

    assert_eq!(
        poll_until_idle(&mut source),
        [Seen::Bytes(0, b"one\n".to_vec())]
    );
    append(&path, b"two\n");
    assert_eq!(
        poll_until_idle(&mut source),
        [Seen::Bytes(0, b"two\n".to_vec())]
    );
    assert_eq!(source.generation(), generation(0));
}

#[test]
fn a_truncated_source_starts_a_new_generation_from_its_start() {
    let dir = TempDir::new("truncate");
    let path = dir.path("app.log");
    write(&path, b"first line\nsecond line\n");
    let mut source = follow(&path);
    poll_until_idle(&mut source);

    truncate_and_write(&path, b"new\n");

    assert_eq!(
        poll_until_idle(&mut source),
        [
            Seen::Reset(1, ResetReason::Truncated),
            Seen::Bytes(1, b"new\n".to_vec()),
        ]
    );
    assert_eq!(source.generation(), generation(1));
}

#[test]
fn a_source_rewritten_past_its_old_length_is_detected_as_truncated() {
    // Copy-truncate rotation: the file is emptied and regrows beyond what
    // was read before the next poll, so it never looks shorter.
    let dir = TempDir::new("regrow");
    let path = dir.path("app.log");
    write(&path, b"aaaa\n");
    let mut source = follow(&path);
    poll_until_idle(&mut source);

    truncate_and_write(&path, b"bbbbbbbbbbbb\n");

    assert_eq!(
        poll_until_idle(&mut source),
        [
            Seen::Reset(1, ResetReason::Truncated),
            Seen::Bytes(1, b"bbbbbbbbbbbb\n".to_vec()),
        ]
    );
}

#[test]
fn a_rotated_source_is_drained_then_followed_at_its_new_file() {
    let dir = TempDir::new("rotate");
    let path = dir.path("app.log");
    write(&path, b"old 1\n");
    let mut source = follow(&path);
    poll_until_idle(&mut source);

    append(&path, b"old 2, written just before rotation\n");
    must(std::fs::rename(&path, dir.path("app.log.1")), "rotate");
    write(&path, b"new 1\n");

    assert_eq!(
        poll_until_idle(&mut source),
        [
            Seen::Bytes(0, b"old 2, written just before rotation\n".to_vec()),
            Seen::Reset(1, ResetReason::Replaced),
            Seen::Bytes(1, b"new 1\n".to_vec()),
        ]
    );
    append(&path, b"new 2\n");
    assert_eq!(
        poll_until_idle(&mut source),
        [Seen::Bytes(1, b"new 2\n".to_vec())]
    );
}

#[test]
fn a_missing_path_keeps_the_old_generation_until_a_file_returns() {
    let dir = TempDir::new("missing");
    let path = dir.path("app.log");
    write(&path, b"old\n");
    let mut source = follow(&path);
    poll_until_idle(&mut source);

    must(std::fs::rename(&path, dir.path("app.log.1")), "rotate");
    assert_eq!(poll_until_idle(&mut source), [Seen::Missing]);
    assert_eq!(source.generation(), generation(0));

    write(&path, b"back\n");
    assert_eq!(
        poll_until_idle(&mut source),
        [
            Seen::Reset(1, ResetReason::Replaced),
            Seen::Bytes(1, b"back\n".to_vec()),
        ]
    );
}

#[test]
fn a_replaced_source_is_reopened_with_its_own_encoding() {
    let dir = TempDir::new("replace");
    let path = dir.path("app.log");
    write(&path, b"utf-8\n");
    let mut source = follow(&path);
    poll_until_idle(&mut source);
    let next = dir.path("app.log.tmp");
    // A different length from the old file: same-size replacements within
    // one timestamp tick are the heuristic's documented blind spot (file
    // IDs remove it).
    let mut utf16 = vec![0xFF, 0xFE];
    utf16.extend("xy\n".encode_utf16().flat_map(u16::to_le_bytes));
    write(&next, &utf16);

    must(std::fs::rename(&next, &path), "replace");

    match must(source.poll(), "poll") {
        FollowEvent::Reset {
            generation,
            reason,
            encoding,
        } => {
            assert_eq!((generation.get(), reason), (1, ResetReason::Replaced));
            assert_eq!(encoding.encoding, SourceEncoding::Utf16Le);
            assert_eq!(encoding.content_start.get(), 2);
        }
        other => panic!("expected a reset, got {other:?}"),
    }
    assert_eq!(
        poll_until_idle(&mut source),
        [Seen::Bytes(1, utf16[2..].to_vec())]
    );
}

#[test]
fn generations_keep_increasing_across_resets() {
    let dir = TempDir::new("generations");
    let path = dir.path("app.log");
    write(&path, b"0000\n");
    let mut source = follow(&path);
    poll_until_idle(&mut source);

    for round in 1..=3_u32 {
        truncate_and_write(&path, format!("{round}\n").as_bytes());
        let seen = poll_until_idle(&mut source);
        assert_eq!(
            seen.first(),
            Some(&Seen::Reset(round, ResetReason::Truncated))
        );
    }
    assert_eq!(source.generation(), generation(3));
}

#[test]
fn the_follower_reports_how_reliable_its_identity_check_is() {
    let dir = TempDir::new("quality");
    let path = dir.path("app.log");
    write(&path, b"line\n");
    let mut source = follow(&path);
    assert_eq!(
        source.identity_quality(),
        None,
        "not checked before the first poll"
    );

    poll_until_idle(&mut source);

    assert_eq!(source.identity_quality(), Some(IdentityQuality::Exact));
}

#[test]
fn a_same_size_replacement_starts_a_new_generation() {
    for round in 0..10 {
        let dir = TempDir::new("same-size");
        let path = dir.path("app.log");
        write(&path, b"aaaa\n");
        let mut source = follow(&path);
        poll_until_idle(&mut source);
        let next = dir.path("app.log.tmp");
        write(&next, b"bbbb\n");

        must(std::fs::rename(&next, &path), "replace");

        assert_eq!(
            poll_until_idle(&mut source),
            [
                Seen::Reset(1, ResetReason::Replaced),
                Seen::Bytes(1, b"bbbb\n".to_vec()),
            ],
            "round {round}"
        );
    }
}

#[test]
fn a_read_limit_below_the_anchor_length_still_follows_and_detects_truncation() {
    // Regression: the truncation anchor used to be read in one piece of
    // TRUNCATION_ANCHOR_LEN bytes, beyond a smaller read limit.
    let dir = TempDir::new("small-limit");
    let path = dir.path("app.log");
    write(&path, &[b'a'; 100]);
    let limits = must(logsy_io::ReadLimits::new(10), "limits");
    let mut source = must(
        logsy_io::FollowedSource::open(&path, logsy_io::EncodingChoice::Detect, limits),
        "follow",
    );

    let delivered: usize = poll_until_idle(&mut source)
        .iter()
        .map(|seen| match seen {
            Seen::Bytes(_, bytes) => bytes.len(),
            other => panic!("unexpected {other:?}"),
        })
        .sum();
    assert_eq!(delivered, 100);

    truncate_and_write(&path, &[b'b'; 120]);
    assert_eq!(
        poll_until_idle(&mut source).first(),
        Some(&Seen::Reset(1, ResetReason::Truncated))
    );
}
