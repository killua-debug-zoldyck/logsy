use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::mpsc::sync_channel;
use std::thread;

use logsy_model::CancellationToken;
use logsy_platform::{OpenFailure, RecentFiles, SourceFile};

use crate::volume::volume;

/// Whether one recent file can be opened now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentFileStatus {
    /// The file, as listed.
    pub path: PathBuf,
    /// Why it cannot be opened, or `None` if it can. The entry stays in the
    /// list either way.
    pub unavailable: Option<OpenFailure>,
}

/// How [`check_recent_files`] ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    /// Every file was reported.
    Completed,
    /// The token was cancelled; the files not reported yet are not known.
    Cancelled,
}

/// Opens and closes every file of `recent` to see whether it can be read, and
/// passes each answer to `on_status` as soon as it is known.
///
/// Files are checked in the order of the list within a volume (a drive or a
/// network share), and each volume has its own thread, so a share that does
/// not answer holds up only its own files. There are at most as many threads
/// as files in the list.
///
/// Run it as a task, never on the UI thread. `cancel` is checked before every
/// file and every answer, but Windows cannot interrupt a call to a dead share:
/// this function returns once that call does, which can take as long as
/// Windows' network timeouts.
///
/// Looking at a file on a network share makes Windows sign in to that server.
pub fn check_recent_files(
    recent: &RecentFiles,
    cancel: &CancellationToken,
    on_status: impl FnMut(RecentFileStatus),
) -> CheckOutcome {
    check_with(recent, cancel, availability, on_status)
}

fn availability(path: &Path) -> Option<OpenFailure> {
    SourceFile::open(path)
        .err()
        .map(|error| OpenFailure::classify(path, &error))
}

fn check_with(
    recent: &RecentFiles,
    cancel: &CancellationToken,
    check: impl Fn(&Path) -> Option<OpenFailure> + Sync,
    mut on_status: impl FnMut(RecentFileStatus),
) -> CheckOutcome {
    let mut volumes: BTreeMap<OsString, Vec<&Path>> = BTreeMap::new();
    for path in recent.iter() {
        volumes.entry(volume(path)).or_default().push(path);
    }
    // Room for every answer, so no thread ever waits to deliver one.
    let (answers, received) = sync_channel(recent.iter().count());
    let check = &check;
    thread::scope(|scope| {
        for paths in volumes.into_values() {
            let answers = answers.clone();
            scope.spawn(move || {
                for path in paths {
                    if cancel.is_cancelled() {
                        return;
                    }
                    let status = RecentFileStatus {
                        path: path.to_owned(),
                        unavailable: check(path),
                    };
                    if answers.send(status).is_err() {
                        return;
                    }
                }
            });
        }
        // Received until the last thread drops its sender.
        drop(answers);
        for status in received {
            if cancel.is_cancelled() {
                return CheckOutcome::Cancelled;
            }
            on_status(status);
        }
        if cancel.is_cancelled() {
            CheckOutcome::Cancelled
        } else {
            CheckOutcome::Completed
        }
    })
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use super::*;

    fn recent(paths: &[&str]) -> RecentFiles {
        let mut recent = RecentFiles::default();
        // The last one used comes first.
        for path in paths.iter().rev() {
            recent
                .used(Path::new(path))
                .unwrap_or_else(|error| panic!("{error}"));
        }
        recent
    }

    /// A check in which paths on the server `dead` answer only once the
    /// returned sender is used or dropped.
    fn blocked(release: Receiver<()>) -> impl Fn(&Path) -> Option<OpenFailure> + Sync {
        let release = Mutex::new(release);
        move |path| {
            if !path.starts_with(r"\\dead\logs") {
                return None;
            }
            let release = release.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = release.recv_timeout(Duration::from_secs(10));
            Some(OpenFailure::Other)
        }
    }

    #[test]
    fn a_share_that_does_not_answer_holds_up_only_its_own_files() {
        let (release, released) = channel();
        let list = recent(&[
            r"\\dead\logs\a.log",
            r"\\DEAD\logs\b.log",
            r"C:\c.log",
            r"\\alive\logs\d.log",
            r"C:\e.log",
        ]);
        let mut order = Vec::new();
        let never = CancellationToken::new();
        let outcome = check_with(&list, &never, blocked(released), |status| {
            order.push(status.path.to_string_lossy().into_owned());
            if order.len() == 3 {
                // Every other file is known: now the server answers, twice.
                let _ = release.send(());
                let _ = release.send(());
            }
        });
        assert_eq!(outcome, CheckOutcome::Completed);
        let (others, dead) = order.split_at(3);
        assert_eq!(dead, [r"\\dead\logs\a.log", r"\\DEAD\logs\b.log"]);
        let mut others = others.to_vec();
        others.sort();
        assert_eq!(others, [r"C:\c.log", r"C:\e.log", r"\\alive\logs\d.log"]);
    }

    #[test]
    fn a_cancelled_check_touches_no_file() {
        let cancel = CancellationToken::new();
        cancel.cancel();
        let touched = |path: &Path| panic!("{} was touched", path.display());
        let outcome = check_with(&recent(&[r"C:\a.log"]), &cancel, touched, |_| {});
        assert_eq!(outcome, CheckOutcome::Cancelled);
    }

    #[test]
    fn cancelling_stops_before_the_next_file() {
        let (release, released) = channel();
        let list = recent(&[r"C:\a.log", r"\\dead\logs\b.log", r"\\dead\logs\c.log"]);
        let cancel = CancellationToken::new();
        let mut seen = Vec::new();
        let outcome = check_with(&list, &cancel, blocked(released), |status| {
            seen.push(status.path);
            cancel.cancel();
            let _ = release.send(());
        });
        assert_eq!(outcome, CheckOutcome::Cancelled);
        assert_eq!(seen, [PathBuf::from(r"C:\a.log")]);
    }
}
