use std::ffi::OsString;
use std::path::{Component, Path};

/// The drive or share of an absolute path, ignoring ASCII letter case: what
/// stops answering as a whole when a share does.
pub(crate) fn volume(path: &Path) -> OsString {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => prefix.as_os_str().to_ascii_lowercase(),
        _ => OsString::new(),
    }
}
