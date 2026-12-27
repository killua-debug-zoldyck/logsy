//! Every decoded character traces back to exactly the bytes it came from.

use std::fs;

use log_gen::{Encoding, GeneratorConfig, write_file};
use logsy_io::{
    DecodedText, EncodingChoice, PositionedReader, ReadLimits, decode, detect_source_encoding,
};
use logsy_model::ByteSpan;

use crate::support::{TempDir, char_spans, must};

/// Generates a file with malformed records (including invalid encoding) in
/// `encoding`, detects its encoding and decodes all of it.
fn decode_generated(dir: &TempDir, encoding: Encoding) -> (Vec<u8>, DecodedText) {
    let path = dir.path().join(format!("{encoding:?}.log"));
    let config = GeneratorConfig {
        target_bytes: 64 * 1024,
        encoding,
        malformed_per_mille: 100,
        seed: 3,
        ..GeneratorConfig::default()
    };
    must(write_file(&config, &path), "generate");
    let bytes = must(fs::read(&path), "read");
    let reader = must(PositionedReader::open(&path, ReadLimits::default()), "open");
    let resolved = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "detect",
    );
    let start = resolved.content_start.get() as usize;
    let decoded = decode(resolved.encoding, &bytes[start..], resolved.content_start);
    (bytes, decoded)
}

fn source_bytes(bytes: &[u8], span: ByteSpan) -> &[u8] {
    &bytes[span.start().get() as usize..span.end().get() as usize]
}

#[test]
fn every_decoded_character_decodes_again_from_its_source_bytes() {
    let dir = TempDir::new("provenance");
    for encoding in [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
    ] {
        let (bytes, decoded) = decode_generated(&dir, encoding);
        assert!(
            decoded.text().contains('\u{FFFD}'),
            "{encoding:?}: fixture has invalid encoding"
        );
        let resolved = must(
            detect_source_encoding(
                &must(
                    PositionedReader::open(
                        &dir.path().join(format!("{encoding:?}.log")),
                        ReadLimits::default(),
                    ),
                    "open",
                ),
                EncodingChoice::Detect,
            ),
            "detect",
        );

        let mut previous_end = resolved.content_start;
        for (character, span) in char_spans(&decoded) {
            assert_eq!(
                span.start(),
                previous_end,
                "{encoding:?}: spans are contiguous"
            );
            previous_end = span.end();
            let again = decode(resolved.encoding, source_bytes(&bytes, span), span.start());
            assert_eq!(
                again.text(),
                character.to_string(),
                "{encoding:?}: bytes at {span:?}"
            );
            assert_eq!(
                decoded
                    .map()
                    .text_offset(span.start())
                    .map(|t| decoded.text()[t..].chars().next()),
                Some(Some(character))
            );
        }
        assert_eq!(
            previous_end.get(),
            bytes.len() as u64,
            "{encoding:?}: spans cover the file"
        );
    }
}

#[test]
fn every_encoding_decodes_to_the_same_text() {
    let dir = TempDir::new("same-text");
    let texts: Vec<String> = [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
    ]
    .into_iter()
    .map(|encoding| decode_generated(&dir, encoding).1.text().to_owned())
    .collect();

    // The size target counts encoded bytes, so files stop at different
    // records; the shorter text must be a prefix of the longer.
    for text in &texts {
        for other in &texts {
            let (short, long) = if text.len() <= other.len() {
                (text, other)
            } else {
                (other, text)
            };
            assert!(long.starts_with(short.as_str()));
        }
    }
}
