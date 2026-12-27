//! A log on disk for the tests of this module, removed when dropped.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_io::{
    EncodingChoice, PositionedReader, ReadLimits, ResolvedEncoding, detect_source_encoding,
};

pub(super) struct TestLog {
    path: PathBuf,
    pub(super) reader: PositionedReader,
    pub(super) encoding: ResolvedEncoding,
}

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

impl TestLog {
    pub(super) fn new(text: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-app-reading-{}-{}.log",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::write(&path, text));
        let reader = must(PositionedReader::open(&path, ReadLimits::default()));
        let encoding = must(detect_source_encoding(&reader, EncodingChoice::Detect));
        Self {
            path,
            reader,
            encoding,
        }
    }
}

impl Drop for TestLog {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
