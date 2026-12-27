use std::path::{Component, Path, Prefix};

/// What opening a path can make Windows contact, decided from its text
/// alone: nothing is opened or looked up.
///
/// It is for paths from an untrusted file. Opening a path on another computer
/// makes Windows sign in there with the user's credentials.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PathReach {
    /// A full path on a drive letter. The letter can still be mapped to a
    /// share; that mapping was made by the user, not by the file.
    Drive,
    /// A network share, or a device or volume name, which can lead to one.
    Network,
    /// Not a full path: what it names depends on the current folder.
    Relative,
}

impl PathReach {
    /// What `path` reaches.
    pub fn of(path: &Path) -> Self {
        let prefix = match path.components().next() {
            Some(Component::Prefix(prefix)) => prefix.kind(),
            _ => return Self::Relative,
        };
        match prefix {
            Prefix::Disk(_) | Prefix::VerbatimDisk(_) if path.is_absolute() => Self::Drive,
            Prefix::Disk(_) | Prefix::VerbatimDisk(_) => Self::Relative,
            Prefix::UNC(..)
            | Prefix::VerbatimUNC(..)
            | Prefix::DeviceNS(_)
            | Prefix::Verbatim(_) => Self::Network,
        }
    }
}
