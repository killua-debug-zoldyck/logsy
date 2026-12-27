use logsy_io::{
    DEFAULT_MAX_READ_LEN, MAX_READ_LEN_CEILING, PositionedReader, ReadError, ReadLimits,
};
use logsy_model::{ByteOffset, ByteSpan};

use crate::support::TempDir;

#[test]
fn zero_limit_is_rejected() {
    let error = ReadLimits::new(0).unwrap_err();

    assert!(
        matches!(error, ReadError::InvalidReadLimit { requested: 0, .. }),
        "got {error:?}"
    );
}

#[test]
fn limit_above_the_ceiling_is_rejected() {
    let error = ReadLimits::new(MAX_READ_LEN_CEILING + 1).unwrap_err();

    assert!(
        matches!(error, ReadError::InvalidReadLimit { .. }),
        "got {error:?}"
    );
}

#[test]
fn limits_between_one_and_the_ceiling_are_accepted() {
    assert_eq!(ReadLimits::new(1).unwrap().max_read_len(), 1);
    assert_eq!(
        ReadLimits::new(MAX_READ_LEN_CEILING)
            .unwrap()
            .max_read_len(),
        MAX_READ_LEN_CEILING
    );
}

#[test]
fn default_limit_is_the_documented_constant() {
    assert_eq!(ReadLimits::default().max_read_len(), DEFAULT_MAX_READ_LEN);
}

#[test]
fn a_buffer_larger_than_the_limit_is_rejected() {
    let dir = TempDir::new("big-buf");
    let path = dir.file("f.log", b"abcdef");
    let reader = PositionedReader::open(&path, ReadLimits::new(4).unwrap()).unwrap();
    let mut buf = [0_u8; 5];

    let error = reader.read_at(ByteOffset::new(0), &mut buf).unwrap_err();

    assert!(
        matches!(
            error,
            ReadError::ReadTooLarge {
                requested: 5,
                limit: 4
            }
        ),
        "got {error:?}"
    );
}

#[test]
fn a_buffer_at_the_limit_is_read() {
    let dir = TempDir::new("limit-buf");
    let path = dir.file("f.log", b"abcdef");
    let reader = PositionedReader::open(&path, ReadLimits::new(4).unwrap()).unwrap();
    let mut buf = [0_u8; 4];

    assert_eq!(reader.read_at(ByteOffset::new(0), &mut buf).unwrap(), 4);
}

#[test]
fn a_span_larger_than_the_limit_is_rejected_before_allocating() {
    let dir = TempDir::new("big-span");
    let path = dir.file("f.log", b"abcdef");
    let reader = PositionedReader::open(&path, ReadLimits::new(4).unwrap()).unwrap();
    let huge = ByteSpan::new(ByteOffset::new(0), ByteOffset::new(u64::MAX)).unwrap();
    let mut out = Vec::new();

    let error = reader.read_span(huge, &mut out).unwrap_err();

    assert!(
        matches!(
            error,
            ReadError::ReadTooLarge {
                requested: u64::MAX,
                limit: 4
            }
        ),
        "got {error:?}"
    );
    assert_eq!(out.capacity(), 0, "nothing was allocated");
}
