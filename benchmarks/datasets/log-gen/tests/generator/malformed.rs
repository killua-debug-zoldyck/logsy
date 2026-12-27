use log_gen::{Encoding, GeneratorConfig};

use crate::support::{generate_bytes, plain_config};

fn all_malformed() -> GeneratorConfig {
    GeneratorConfig {
        malformed_per_mille: 1000,
        target_bytes: 64 * 1024,
        ..plain_config()
    }
}

#[test]
fn every_record_malformed_is_counted() {
    let (_, summary) = generate_bytes(&all_malformed());
    assert_eq!(summary.malformed_records, summary.records);
}

#[test]
fn malformed_records_include_each_kind() {
    let (bytes, _) = generate_bytes(&all_malformed());
    let lossy = String::from_utf8_lossy(&bytes);

    assert!(lossy.contains('\u{FFFD}'), "no invalid UTF-8");
    assert!(lossy.contains('\0'), "no NUL byte");
    assert!(lossy.contains("-13-"), "no invalid month");
    assert!(
        lossy.lines().any(|line| !line.starts_with("20")),
        "no line without a timestamp"
    );
}

#[test]
fn invalid_utf16_is_an_unpaired_surrogate() {
    let (bytes, _) = generate_bytes(&GeneratorConfig {
        encoding: Encoding::Utf16Le,
        ..all_malformed()
    });
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    assert!(String::from_utf16(&units).is_err());
}

#[test]
fn partial_final_record_has_no_terminator() {
    let (bytes, summary) = generate_bytes(&GeneratorConfig {
        partial_final_record: true,
        ..plain_config()
    });
    assert_ne!(bytes.last(), Some(&b'\n'));
    let newlines = bytes.iter().filter(|byte| **byte == b'\n').count() as u64;
    assert_eq!(summary.physical_lines, newlines + 1);
}
