use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use crate::atomic_file::{keep_copy, replace_file};

/// While another process renames a new file over this one, Windows can report
/// it for an instant as missing (seen about once in ten thousand
/// replacements) or, with two such processes, as access denied. Believing
/// that would silently give the defaults, so it is looked at again: ten times
/// in all, after these pauses. Under load the window can outlast a few
/// milliseconds, so they grow; their sum, 159 ms, bounds the wait. A file
/// that is really missing or denied costs that wait, once, at start-up.
const PAUSES: [Duration; 9] = [
    Duration::from_millis(1),
    Duration::from_millis(2),
    Duration::from_millis(4),
    Duration::from_millis(8),
    Duration::from_millis(16),
    Duration::from_millis(32),
    Duration::from_millis(32),
    Duration::from_millis(32),
    Duration::from_millis(32),
];

/// Why the text of one of Logsy's own files could not be read.
pub(crate) enum ReadTextError {
    Io(io::Error),
    NotUtf8,
}

/// Why one of Logsy's own files could not be replaced. It is unchanged.
pub(crate) enum ReplaceError {
    KeepAside(io::Error),
    Write(io::Error),
}

/// The text of a small file that Logsy owns, or `None` if there is none. At
/// most one byte more than `max_len` is read: enough for whoever parses it to
/// refuse it for its length.
pub(crate) fn read_text(path: &Path, max_len: usize) -> Result<Option<String>, ReadTextError> {
    match look_again(|| read_bounded(path, max_len)) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| ReadTextError::NotUtf8),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ReadTextError::Io(error)),
    }
}

/// Replaces the file at `path` with `text`, whole or not at all. If what is
/// there is `unusable`, it is copied aside first and the copy's path is
/// returned.
pub(crate) fn replace_text(
    path: &Path,
    text: &str,
    unusable: bool,
) -> Result<Option<PathBuf>, ReplaceError> {
    let kept_aside = if unusable {
        Some(keep_copy(path).map_err(ReplaceError::KeepAside)?)
    } else {
        None
    };
    replace_file(path, text.as_bytes()).map_err(ReplaceError::Write)?;
    Ok(kept_aside)
}

/// The result of `read`, trying again before believing that the file is
/// missing or denied.
fn look_again<T>(mut read: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for pause in PAUSES {
        match read() {
            Err(error) if is_seen_while_replaced(&error) => thread::sleep(pause),
            decided => return decided,
        }
    }
    read()
}

fn is_seen_while_replaced(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
    )
}

fn read_bounded(path: &Path, max_len: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(max_len as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind};
    use std::time::{Duration, Instant};

    use super::{PAUSES, look_again};

    /// Reads that fail with `failures` in turn and then succeed, and how
    /// many reads were made.
    fn after(failures: &[ErrorKind]) -> (Result<(), ErrorKind>, usize) {
        let mut reads = 0;
        let result = look_again(|| {
            reads += 1;
            match failures.get(reads - 1) {
                Some(kind) => Err(io::Error::from(*kind)),
                None => Ok(()),
            }
        });
        (result.map_err(|error| error.kind()), reads)
    }

    #[test]
    fn a_file_that_is_being_replaced_is_looked_at_again() {
        assert_eq!(after(&[]), (Ok(()), 1));
        assert_eq!(after(&[ErrorKind::NotFound]), (Ok(()), 2));
        let denied_then_missing = [ErrorKind::PermissionDenied, ErrorKind::NotFound];
        assert_eq!(after(&denied_then_missing), (Ok(()), 3));
    }

    #[test]
    fn a_lasting_failure_is_believed_and_others_are_at_once() {
        for lasting in [ErrorKind::NotFound, ErrorKind::PermissionDenied] {
            assert_eq!(after(&[lasting; 20]), (Err(lasting), 10));
        }
        let other = ErrorKind::IsADirectory;
        assert_eq!(after(&[other; 20]), (Err(other), 1));
    }

    #[test]
    fn the_pauses_grow_and_stay_under_200_ms_in_all() {
        assert!(PAUSES.windows(2).all(|pair| pair[0] <= pair[1]));
        let total: Duration = PAUSES.iter().sum();
        assert!(total < Duration::from_millis(200), "{total:?} in all");
    }

    /// The file is missing for the first 100 ms, as while a rename under
    /// load replaces it, and then there. A sleep is never shorter than asked,
    /// so the pauses outlast the window whatever the machine's load.
    #[test]
    fn a_rename_window_of_100_ms_is_waited_out() {
        let window = Duration::from_millis(100);
        let start = Instant::now();
        let result = look_again(|| {
            if start.elapsed() < window {
                Err(io::Error::from(ErrorKind::NotFound))
            } else {
                Ok(())
            }
        });
        assert!(
            result.is_ok(),
            "believed missing after {:?}",
            start.elapsed()
        );
    }
}
