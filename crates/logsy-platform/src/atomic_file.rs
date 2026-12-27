use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Most names tried for a new file beside another: a guard against a folder
/// full of leftovers, never reached in practice.
const MAX_NAMES: u32 = 1_000;

/// Replaces the file at `path`, or creates it and its folder, so that at any
/// moment `path` holds the whole old content or the whole new one.
///
/// The bytes go to a new file in the same folder, are synced to disk, and
/// the file is renamed over `path`. If anything fails, `path` is unchanged
/// and the new file is removed.
pub(crate) fn replace_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let (temporary, mut file) = create_beside(path, || {
        format!(
            ".tmp-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        )
    })?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let replaced = written.and_then(|()| fs::rename(&temporary, path));
    if replaced.is_err() {
        // Best effort: the original error is the one to report.
        let _ = fs::remove_file(&temporary);
    }
    replaced
}

/// Copies the file at `path` to the first free name `<name>.corrupt-<n>`
/// beside it, synced to disk, and returns that name. Never overwrites.
pub(crate) fn keep_copy(path: &Path) -> io::Result<PathBuf> {
    let mut source = File::open(path)?;
    let mut number = 0;
    let (kept, mut file) = create_beside(path, || {
        number += 1;
        format!(".corrupt-{number}")
    })?;
    let copied = io::copy(&mut source, &mut file).and_then(|_| file.sync_all());
    drop(file);
    if let Err(error) = copied {
        let _ = fs::remove_file(&kept);
        return Err(error);
    }
    Ok(kept)
}

/// Creates a new file beside `path`, named after it with the first free
/// suffix that `next_suffix` gives.
fn create_beside(
    path: &Path,
    mut next_suffix: impl FnMut() -> String,
) -> io::Result<(PathBuf, File)> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the path names no file"))?;
    for _ in 0..MAX_NAMES {
        let mut beside = OsString::from(name);
        beside.push(next_suffix());
        let beside = path.with_file_name(beside);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&beside)
        {
            Ok(file) => return Ok((beside, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "every name tried beside it is taken: delete old .corrupt and .tmp files",
    ))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{MAX_NAMES, keep_copy};

    #[test]
    fn keeping_a_copy_gives_up_rather_than_overwriting() {
        let folder =
            std::env::temp_dir().join(format!("logsy-platform-keep-copy-{}", std::process::id()));
        fs::create_dir(&folder).expect("folder");
        let path = folder.join("settings.toml");
        fs::write(&path, "damaged").expect("write");
        for number in 1..=MAX_NAMES {
            let taken = folder.join(format!("settings.toml.corrupt-{number}"));
            fs::write(taken, "earlier").expect("write");
        }
        let result = keep_copy(&path);
        let last = folder.join(format!("settings.toml.corrupt-{MAX_NAMES}"));
        let untouched = fs::read_to_string(last).expect("read");
        fs::remove_dir_all(&folder).expect("cleanup");
        assert!(result.is_err());
        assert_eq!(untouched, "earlier");
    }
}
