use std::io;

use crate::path_identity::by_ids;
use crate::{FileId, FileSnapshot, IdentityCheck, IdentityQuality, PathIdentity, SourceFile};

/// Which file a source was at one moment, kept after the file was closed so
/// that a later open can be compared with it. While a file is open,
/// [`check_path_identity`](crate::check_path_identity) decides instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    /// Its ID, where IDs are reliable (see [`SourceFile::file_id`]).
    pub id: Option<FileId>,
    /// Its length and times at that moment.
    pub snapshot: FileSnapshot,
}

impl FileIdentity {
    /// The identity of `file` now.
    ///
    /// # Errors
    ///
    /// Returns the operating system error if its ID or metadata cannot be
    /// read.
    pub fn of(file: &SourceFile) -> io::Result<Self> {
        Ok(Self {
            id: file.file_id()?,
            snapshot: file.snapshot()?,
        })
    }

    /// Whether `later`, an identity taken after this one, is the same file,
    /// which may have been written to since. Never
    /// [`PathIdentity::Missing`].
    ///
    /// With IDs on both sides the answer is [`IdentityQuality::Exact`].
    /// Otherwise the creation times must match and the last write must not
    /// be earlier, and the answer is [`IdentityQuality::Degraded`]. It says
    /// nothing about the content: the same file may have been emptied.
    pub fn check(&self, later: &Self) -> IdentityCheck {
        if let (Some(id), Some(later)) = (self.id, later.id) {
            return by_ids(id, later);
        }
        let created = same_or_unknown(self.snapshot.created, later.snapshot.created, |a, b| a == b);
        let modified = same_or_unknown(self.snapshot.modified, later.snapshot.modified, |a, b| {
            a <= b
        });
        IdentityCheck {
            identity: if created && modified {
                PathIdentity::Same
            } else {
                PathIdentity::Replaced
            },
            quality: IdentityQuality::Degraded,
        }
    }
}

/// Whether `matches` holds, or a file system without this time leaves it
/// open.
fn same_or_unknown<T>(before: Option<T>, later: Option<T>, matches: fn(&T, &T) -> bool) -> bool {
    match (before, later) {
        (Some(before), Some(later)) => matches(&before, &later),
        _ => true,
    }
}
