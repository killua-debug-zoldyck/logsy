use std::io;
use std::path::Path;

use crate::{FileId, FileSnapshot, SourceFile};

/// Whether a path still names the file a [`SourceFile`] has open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PathIdentity {
    /// The path names the open file, as far as the heuristics can tell.
    Same,
    /// The path names a different file: the open one was rotated, replaced
    /// or recreated.
    Replaced,
    /// The path names no file now, for example between a rotation's rename
    /// and the new file's creation.
    Missing,
}

/// How reliable an identity decision is (glossary: "File identity").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IdentityQuality {
    /// Decided by file IDs, which name one file for its whole life.
    Exact,
    /// Decided by size and timestamp heuristics, because file IDs are not
    /// reliable for one of the files: it is on an SMB share or a file system
    /// without stable IDs. Shown to the user as a degraded identity.
    Degraded,
}

/// The outcome of [`check_path_identity`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IdentityCheck {
    /// Whether the path still names the open file.
    pub identity: PathIdentity,
    /// How that was decided.
    pub quality: IdentityQuality,
}

/// Decides whether `path` still names the file `file` has open.
///
/// When both the open file and the file at the path have file IDs (local
/// NTFS or ReFS), they are compared: equal IDs mean the same file, and the
/// check is [`IdentityQuality::Exact`]. Otherwise (an SMB share, or a file
/// system without stable IDs) size and timestamp heuristics decide, and the
/// check is [`IdentityQuality::Degraded`].
///
/// For the heuristics, the open file is sampled before and after the path. If they are the same
/// file, the path's length and last-write time lie between the two samples
/// (a writer only makes them grow) and its creation time equals the open
/// file's. Anything else means a different file.
///
/// Known blind spot: a new file with the same length and last-write time as
/// the old, and the old file's creation time (NTFS restores it when a file
/// is recreated under a recently freed name, "tunnelling"), looks the same
/// until either file changes.
///
/// # Errors
///
/// Returns the operating system error if either file's metadata cannot be
/// read, other than the path naming nothing.
pub fn check_path_identity(file: &SourceFile, path: &Path) -> io::Result<IdentityCheck> {
    if let Some(open) = file.file_id()? {
        let named = match SourceFile::open(path) {
            Ok(named) => named.file_id()?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(IdentityCheck {
                    identity: PathIdentity::Missing,
                    quality: IdentityQuality::Exact,
                });
            }
            Err(error) => return Err(error),
        };
        if let Some(named) = named {
            return Ok(by_ids(open, named));
        }
    }
    by_heuristics(file, path)
}

pub(crate) fn by_ids(open: FileId, named: FileId) -> IdentityCheck {
    IdentityCheck {
        identity: if open == named {
            PathIdentity::Same
        } else {
            PathIdentity::Replaced
        },
        quality: IdentityQuality::Exact,
    }
}

fn by_heuristics(file: &SourceFile, path: &Path) -> io::Result<IdentityCheck> {
    let before = file.snapshot()?;
    let identity = match FileSnapshot::of_path(path)? {
        None => PathIdentity::Missing,
        Some(named) if is_same(before, named, file.snapshot()?) => PathIdentity::Same,
        Some(_) => PathIdentity::Replaced,
    };
    Ok(IdentityCheck {
        identity,
        quality: IdentityQuality::Degraded,
    })
}

fn within<T: PartialOrd>(low: T, value: T, high: T) -> bool {
    low <= value && value <= high
}

fn is_same(before: FileSnapshot, named: FileSnapshot, after: FileSnapshot) -> bool {
    let created_matches = match (before.created, named.created) {
        (Some(open), Some(at_path)) => open == at_path,
        _ => true,
    };
    let modified_within = match (before.modified, named.modified, after.modified) {
        (Some(low), Some(value), Some(high)) => within(low, value, high),
        _ => true,
    };
    created_matches && modified_within && within(before.len, named.len, after.len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(byte: u8) -> FileId {
        FileId::from_parts(7, [byte; 16])
    }

    fn snapshot(len: u64, modified: u64, created: u64) -> FileSnapshot {
        let at = |seconds| Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds));
        FileSnapshot {
            len,
            modified: at(modified),
            created: at(created),
        }
    }

    #[test]
    fn heuristics_accept_a_file_growing_between_samples() {
        let before = snapshot(10, 100, 1);
        let after = snapshot(20, 105, 1);

        assert!(is_same(before, snapshot(10, 100, 1), after));
        assert!(is_same(before, snapshot(15, 103, 1), after));
    }

    #[test]
    fn heuristics_reject_another_length_time_or_creation() {
        let before = snapshot(10, 100, 1);
        let after = snapshot(10, 100, 1);

        assert!(!is_same(before, snapshot(4, 100, 1), after), "shorter");
        assert!(!is_same(before, snapshot(11, 100, 1), after), "longer");
        assert!(
            !is_same(before, snapshot(10, 101, 1), after),
            "written later"
        );
        assert!(
            !is_same(before, snapshot(10, 100, 2), after),
            "created later"
        );
    }

    #[test]
    fn equal_ids_are_the_same_file_exactly() {
        assert_eq!(
            by_ids(id(1), id(1)),
            IdentityCheck {
                identity: PathIdentity::Same,
                quality: IdentityQuality::Exact
            }
        );
        assert_eq!(by_ids(id(1), id(2)).identity, PathIdentity::Replaced);
        assert_ne!(
            FileId::from_parts(1, [3; 16]),
            FileId::from_parts(2, [3; 16])
        );
    }
}
