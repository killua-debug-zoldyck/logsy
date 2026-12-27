//! A character split across appends is held back until it is complete, so
//! decoding the delivered bytes never shows a split as U+FFFD.

use logsy_io::{
    AppendReader, Appended, EncodingChoice, ReadLimits, SourceEncoding, decode, resolve_encoding,
};
use logsy_model::ByteOffset;

use crate::support::{GrowingLog, drain, must, utf16_be, utf16_le};

fn follower(encoding: SourceEncoding) -> AppendReader {
    AppendReader::new(
        resolve_encoding(EncodingChoice::Override(encoding), b""),
        ByteOffset::new(0),
        ReadLimits::default(),
    )
}

/// Appends `bytes` one at a time, polling after each, and returns the
/// decoded text of every delivery and the held-back counts seen.
fn trickle(encoding: SourceEncoding, bytes: &[u8]) -> (Vec<String>, Vec<u64>) {
    let mut log = GrowingLog::new("trickle", b"");
    let reader = log.reader();
    let mut append = follower(encoding);
    let mut texts = Vec::new();
    let mut held = Vec::new();
    for byte in bytes {
        log.append(&[*byte]);
        let (delivered, held_back) = drain(&mut append, &reader);
        held.push(held_back);
        for (span, delivered_bytes) in delivered {
            texts.push(
                decode(encoding, &delivered_bytes, span.start())
                    .text()
                    .to_owned(),
            );
        }
    }
    (texts, held)
}

#[test]
fn a_utf8_character_arrives_whole_however_its_bytes_are_split() {
    let text = "aé€😀\n";
    let (texts, held) = trickle(SourceEncoding::Utf8, text.as_bytes());

    assert_eq!(texts, vec!["a", "é", "€", "😀", "\n"]);
    assert!(texts.iter().all(|piece| !piece.contains('\u{FFFD}')));
    assert_eq!(held, vec![0, 1, 0, 1, 2, 0, 1, 2, 3, 0, 0]);
}

#[test]
fn a_utf16_unit_or_surrogate_pair_arrives_whole() {
    for (encoding, bytes) in [
        (SourceEncoding::Utf16Le, utf16_le("a😀\n")),
        (SourceEncoding::Utf16Be, utf16_be("a😀\n")),
    ] {
        let (texts, held) = trickle(encoding, &bytes);

        assert_eq!(texts, vec!["a", "😀", "\n"], "{encoding:?}");
        assert_eq!(held, vec![1, 0, 1, 2, 3, 0, 1, 0], "{encoding:?}");
    }
}

#[test]
fn invalid_bytes_are_delivered_not_held_forever() {
    let mut log = GrowingLog::new("invalid", b"");
    let reader = log.reader();
    let mut append = follower(SourceEncoding::Utf8);
    log.append(b"ok\xFF");

    let polled = must(append.poll(&reader), "poll");

    let Appended::Bytes {
        bytes, held_back, ..
    } = polled
    else {
        panic!("got {polled:?}");
    };
    assert_eq!(
        bytes, b"ok\xFF",
        "a byte that can start no character is not held"
    );
    assert_eq!(held_back, 0);
}
