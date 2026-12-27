use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::thread::{self, JoinHandle};

use logsy_io::PathReach;
use logsy_model::SourceId;
use logsy_platform::{DirectoryChange, DirectoryWatcher};

use super::command::Command;

/// Most folders that Windows is asked to watch. Each takes two threads. Files
/// in further folders are found by polling alone, at most two seconds later
/// by default.
pub const MAX_WATCHED_FOLDERS: usize = 16;

/// Changes of one folder that can wait to be passed on.
const CHANGES_WAITING: usize = 64;

/// Change notifications for the folders of the open files. They only make a
/// poll come sooner: a folder that cannot be watched, such as one on a
/// network, is left to polling.
pub(super) struct FolderWatches {
    commands: SyncSender<Command>,
    folders: BTreeMap<PathBuf, Folder>,
}

struct Folder {
    files: Vec<(SourceId, OsString)>,
    watch: Option<Watch>,
}

struct Watch {
    watcher: DirectoryWatcher,
    forwarder: JoinHandle<()>,
}

impl FolderWatches {
    pub(super) fn new(commands: SyncSender<Command>) -> Self {
        Self {
            commands,
            folders: BTreeMap::new(),
        }
    }

    /// Watches the folder of the file at `path`.
    pub(super) fn add(&mut self, source: SourceId, path: &Path) {
        let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
            return;
        };
        let watched = self.folders.values().filter(|one| one.watch.is_some());
        let has_room = watched.count() < MAX_WATCHED_FOLDERS;
        let commands = &self.commands;
        let entry = self.folders.entry(folder.to_owned());
        let entry = entry.or_insert_with(|| Folder {
            files: Vec::new(),
            watch: has_room.then(|| watch(folder, commands)).flatten(),
        });
        entry.files.push((source, name.to_owned()));
    }

    /// Stops watching the folder of `source` if no other file is in it.
    pub(super) fn remove(&mut self, source: SourceId) {
        let mut unused = Vec::new();
        for (path, folder) in &mut self.folders {
            folder.files.retain(|(other, _)| *other != source);
            if folder.files.is_empty() {
                unused.push(path.clone());
            }
        }
        for path in unused {
            if let Some(watch) = self.folders.remove(&path).and_then(|one| one.watch) {
                watch.stop();
            }
        }
    }

    /// The sources that `change` in `folder` can concern.
    pub(super) fn sources_of(&self, folder: &Path, change: &DirectoryChange) -> Vec<SourceId> {
        let Some(folder) = self.folders.get(folder) else {
            return Vec::new();
        };
        let concerns = |name: &OsString| match change {
            DirectoryChange::Changed(changed) => changed.eq_ignore_ascii_case(name),
            // Which files changed is not known.
            _ => true,
        };
        let files = folder.files.iter();
        files
            .filter(|(_, name)| concerns(name))
            .map(|(source, _)| *source)
            .collect()
    }

    /// Stops watching, which takes at most about a second for each folder.
    pub(super) fn stop(&mut self) {
        for folder in std::mem::take(&mut self.folders).into_values() {
            if let Some(watch) = folder.watch {
                watch.stop();
            }
        }
    }
}

impl Watch {
    fn stop(self) {
        // Once the watcher is gone, so is the sender, and the forwarder ends.
        // If it did not stop in time, its thread ends with the next change in
        // the folder; waiting for the forwarder would wait for that.
        if self.watcher.stop().is_ok() {
            let _ = self.forwarder.join();
        }
    }
}

/// Starts watching, or gives up: polling does the work then.
fn watch(folder: &Path, commands: &SyncSender<Command>) -> Option<Watch> {
    // Opening a folder on a share that went away would hold up every source.
    if PathReach::of(folder) != PathReach::Drive {
        return None;
    }
    let (sender, changes) = sync_channel(CHANGES_WAITING);
    let watcher = DirectoryWatcher::start(folder, sender).ok()?;
    let commands = commands.clone();
    let folder = Arc::new(folder.to_owned());
    let forwarder = thread::Builder::new()
        .name("logsy-folder-changes".to_owned())
        .spawn(move || {
            for change in changes {
                let command = Command::FolderChanged(Arc::clone(&folder), change);
                // Never waits: the driver may be waiting for this thread to
                // end. A lost hint is found by polling.
                if let Err(TrySendError::Disconnected(_)) = commands.try_send(command) {
                    return;
                }
            }
        })
        .ok()?;
    Some(Watch { watcher, forwarder })
}
