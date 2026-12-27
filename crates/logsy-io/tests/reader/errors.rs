use std::io::ErrorKind;

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;

use logsy_io::{OpenFailure, PositionedReader, ReadError, ReadLimits};

use crate::support::TempDir;

#[test]
fn opening_a_missing_file_reports_the_path() {
    let dir = TempDir::new("missing");
    let missing = dir.path().join("absent.log");

    let error = PositionedReader::open(&missing, ReadLimits::default()).unwrap_err();

    match &error {
        ReadError::Open {
            path,
            reason,
            source,
        } => {
            assert_eq!(path, &missing);
            assert_eq!(*reason, OpenFailure::NotFound);
            assert_eq!(source.kind(), ErrorKind::NotFound);
        }
        other => panic!("expected an open error, got {other:?}"),
    }
    let message = error.to_string();
    assert!(
        message.contains("absent.log"),
        "message names the file: {message}"
    );
    assert!(
        std::error::Error::source(&error).is_some(),
        "keeps the io error"
    );
}

#[test]
fn opening_a_directory_is_an_open_error() {
    let dir = TempDir::new("directory");

    let error = PositionedReader::open(dir.path(), ReadLimits::default()).unwrap_err();

    assert!(
        matches!(
            error,
            ReadError::Open {
                reason: OpenFailure::IsDirectory,
                ..
            }
        ),
        "got {error:?}"
    );
}

#[test]
fn a_file_in_use_gets_an_actionable_message() {
    let dir = TempDir::new("in-use");
    let path = dir.file("locked.log", b"held");
    let _holder = OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(&path)
        .unwrap();

    let error = PositionedReader::open(&path, ReadLimits::default()).unwrap_err();

    assert!(
        matches!(
            error,
            ReadError::Open {
                reason: OpenFailure::InUse,
                ..
            }
        ),
        "got {error:?}"
    );
    let message = error.to_string();
    assert!(message.contains("locked.log"), "{message}");
    assert!(
        message.contains("another process"),
        "says what to do: {message}"
    );
}

#[test]
fn read_error_can_cross_threads() {
    fn assert_send_sync<T: Send + Sync + 'static>() {}
    assert_send_sync::<ReadError>();
}
