use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use logsy_io::PositionedReader;

/// The readers that the segments of one search read through: the caller's,
/// then handles of their own to the same file, opened when a segment needs
/// one and kept for the next until the search ends.
///
/// Windows serializes the reads made through one handle, so segments sharing
/// the caller's reader would wait for each other: measured on 2026-12-25,
/// a 1 GiB search took twice as long that way (`docs/how-it-works/performance.html`,
/// "Parallel search"). There are never more handles than segments searched
/// at once. Where another handle to the same file cannot be had (the path
/// names another file now, or the file system has no reliable file IDs),
/// segments share the caller's reader: slower, with the same results.
#[derive(Debug)]
pub(crate) struct SegmentReaders<'r> {
    shared: &'r PositionedReader,
    /// Whether no segment is reading through `shared`.
    shared_free: AtomicBool,
    spare: Mutex<Vec<PositionedReader>>,
    /// Set once another handle could not be had, so it is not tried again.
    no_more: AtomicBool,
}

impl<'r> SegmentReaders<'r> {
    pub(crate) fn new(shared: &'r PositionedReader) -> Self {
        Self {
            shared,
            shared_free: AtomicBool::new(true),
            spare: Mutex::new(Vec::new()),
            no_more: AtomicBool::new(false),
        }
    }

    /// Runs `work` with a reader that no other segment is reading through,
    /// where one can be had.
    pub(crate) fn with_reader<T>(&self, work: impl FnOnce(&PositionedReader) -> T) -> T {
        if self.shared_free.swap(false, Ordering::AcqRel) {
            let done = work(self.shared);
            self.shared_free.store(true, Ordering::Release);
            return done;
        }
        let Some(own) = self.spare_or_new() else {
            return work(self.shared);
        };
        let done = work(&own);
        self.spare
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(own);
        done
    }

    fn spare_or_new(&self) -> Option<PositionedReader> {
        let spare = self
            .spare
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop();
        if spare.is_some() || self.no_more.load(Ordering::Acquire) {
            return spare;
        }
        // An error here only costs speed: the reads themselves go through
        // the caller's reader, which reports any failure.
        let opened = self.shared.reopen().ok().flatten();
        if opened.is_none() {
            self.no_more.store(true, Ordering::Release);
        }
        opened
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use logsy_io::ReadLimits;

    use super::*;

    fn temp(name: &str, contents: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "logsy-segment-readers-{}-{name}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("{error}"));
        let path = dir.join("app.log");
        fs::write(&path, contents).unwrap_or_else(|error| panic!("{error}"));
        path
    }

    fn open(path: &std::path::Path) -> PositionedReader {
        PositionedReader::open(path, ReadLimits::default())
            .unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn a_segment_reading_while_another_does_gets_a_handle_of_its_own() {
        let path = temp("own", b"text");
        let shared = open(&path);
        let readers = SegmentReaders::new(&shared);
        readers.with_reader(|outer| {
            assert!(std::ptr::eq(outer, &shared), "the caller's reader first");
            readers.with_reader(|inner| {
                assert!(!std::ptr::eq(inner, &shared), "a handle of its own");
                let mut buf = [0; 4];
                let read = inner
                    .read_at(logsy_model::ByteOffset::new(0), &mut buf)
                    .unwrap_or_else(|error| panic!("{error}"));
                assert_eq!(&buf[..read], b"text");
            });
        });
        let _ = fs::remove_dir_all(path.parent().unwrap_or(&path));
    }

    #[test]
    fn segments_share_the_callers_reader_when_the_path_names_another_file() {
        let path = temp("replaced", b"first");
        let shared = open(&path);
        fs::rename(&path, path.with_extension("1")).unwrap_or_else(|error| panic!("{error}"));
        fs::write(&path, b"second").unwrap_or_else(|error| panic!("{error}"));
        let readers = SegmentReaders::new(&shared);
        readers.with_reader(|_| {
            readers.with_reader(|inner| assert!(std::ptr::eq(inner, &shared)));
            readers.with_reader(|inner| assert!(std::ptr::eq(inner, &shared)));
        });
        let _ = fs::remove_dir_all(path.parent().unwrap_or(&path));
    }
}
