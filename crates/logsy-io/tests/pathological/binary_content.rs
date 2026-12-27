use logsy_io::{SourceEncoding, decode, read_text_prefix};
use logsy_model::ByteOffset;

use crate::support::{TempDir, must, noise, reader, span};

#[test]
fn binary_bytes_decode_in_every_encoding_with_full_provenance() {
    let bytes = noise(64 * 1024, 11);
    for encoding in [
        SourceEncoding::Utf8,
        SourceEncoding::Utf16Le,
        SourceEncoding::Utf16Be,
    ] {
        let decoded = decode(encoding, &bytes, ByteOffset::new(0));

        assert_eq!(
            decoded.map().source_offset(decoded.text().len()),
            Some(ByteOffset::new(bytes.len() as u64)),
            "{encoding:?}: the text covers every byte"
        );
        assert_eq!(decoded.map().text_offset(ByteOffset::new(0)), Some(0));
    }
}

#[test]
fn nul_bytes_are_ordinary_content() {
    let dir = TempDir::new("nul");
    let path = dir.file("nul.log", b"a\0b\0\0c");
    let reader = reader(&path);

    let prefix = must(
        read_text_prefix(&reader, span(0, 6), SourceEncoding::Utf8, 100),
        "prefix",
    );

    assert_eq!(prefix.text.text(), "a\0b\0\0c");
}

#[test]
fn truncated_binary_prefixes_never_panic() {
    let dir = TempDir::new("noise-prefix");
    let bytes = noise(4096, 5);
    let path = dir.file("noise.log", &bytes);
    let reader = reader(&path);

    for encoding in [
        SourceEncoding::Utf8,
        SourceEncoding::Utf16Le,
        SourceEncoding::Utf16Be,
    ] {
        for limit in 0..64 {
            let prefix = must(
                read_text_prefix(&reader, span(0, 4096), encoding, limit),
                "prefix",
            );
            assert!(prefix.read.len() <= limit as u64);
            assert!(prefix.truncated);
        }
    }
}
