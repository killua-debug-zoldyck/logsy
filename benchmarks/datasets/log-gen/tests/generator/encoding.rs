use log_gen::{Encoding, GeneratorConfig};

use crate::support::{generate_bytes, plain_config};

fn generate_with(encoding: Encoding) -> Vec<u8> {
    generate_bytes(&GeneratorConfig {
        encoding,
        ..plain_config()
    })
    .0
}

fn utf16_units(bytes: &[u8], little_endian: bool) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes(*pair)
            } else {
                u16::from_be_bytes(*pair)
            }
        })
        .collect()
}

#[test]
fn utf8_has_no_bom() {
    let bytes = generate_with(Encoding::Utf8);
    assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(String::from_utf8(bytes).is_ok());
}

#[test]
fn utf8_bom_prefixes_the_same_text() {
    let plain = generate_with(Encoding::Utf8);
    let with_bom = generate_with(Encoding::Utf8Bom);
    assert_eq!(&with_bom[..3], &[0xEF, 0xBB, 0xBF]);
    assert_eq!(&with_bom[3..], &plain[..]);
}

#[test]
fn utf16_little_and_big_endian_encode_the_same_text() {
    // The target counts encoded bytes, so UTF-16 output holds fewer records
    // than UTF-8 output of the same target: compare against a prefix.
    let plain = String::from_utf8(generate_with(Encoding::Utf8))
        .unwrap_or_else(|error| panic!("expected UTF-8: {error}"));
    let plain_units: Vec<u16> = plain.encode_utf16().collect();

    let little = generate_with(Encoding::Utf16Le);
    let big = generate_with(Encoding::Utf16Be);
    assert_eq!(&little[..2], &[0xFF, 0xFE]);
    assert_eq!(&big[..2], &[0xFE, 0xFF]);

    let little_units = utf16_units(&little[2..], true);
    let big_units = utf16_units(&big[2..], false);
    assert_eq!(little_units, big_units);
    assert!(!little_units.is_empty());
    assert!(plain_units.starts_with(&little_units));
    assert_eq!(little_units.last(), Some(&u16::from(b'\n')));
}

#[test]
fn summary_bytes_count_encoded_output() {
    let (bytes, summary) = generate_bytes(&GeneratorConfig {
        encoding: Encoding::Utf16Le,
        ..plain_config()
    });
    assert_eq!(summary.bytes, bytes.len() as u64);
    assert!(summary.bytes >= plain_config().target_bytes);
}

#[test]
fn non_ascii_text_appears_in_messages() {
    let text = String::from_utf8(
        generate_bytes(&log_gen::GeneratorConfig {
            target_bytes: 64 * 1024,
            ..plain_config()
        })
        .0,
    )
    .unwrap_or_else(|error| panic!("expected UTF-8: {error}"));
    assert!(!text.is_ascii(), "no non-ASCII characters generated");
}
