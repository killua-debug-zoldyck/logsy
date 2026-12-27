//! Directory change notifications: changes in a watched folder
//! arrive on the channel, and stopping ends the watcher thread.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

use logsy_platform::{DirectoryChange, DirectoryWatcher};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-platform-watch-{}-{name}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Waits up to five seconds for a change naming `name`.
fn wait_for(receiver: &Receiver<DirectoryChange>, name: &str) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match receiver.recv_timeout(left) {
            Ok(DirectoryChange::Changed(changed)) if changed == name => {
                return true;
            }
            Ok(DirectoryChange::Overflow) => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

#[test]
fn a_change_in_the_watched_folder_is_reported() {
    let dir = TempDir::new("change");
    let (sender, receiver) = sync_channel(64);
    let watcher = DirectoryWatcher::start(&dir.0, sender).unwrap_or_else(|error| panic!("{error}"));
    // Give the thread time to block in its first call.
    std::thread::sleep(Duration::from_millis(100));

    fs::write(dir.0.join("app.log"), b"line\n").unwrap_or_else(|error| panic!("{error}"));

    assert!(
        wait_for(&receiver, "app.log"),
        "no notification for app.log"
    );
    watcher
        .stop()
        .unwrap_or_else(|error| panic!("stop: {error}"));
}

#[test]
fn stopping_ends_the_thread_and_closes_the_channel() {
    let dir = TempDir::new("stop");
    let (sender, receiver) = sync_channel(4);
    let watcher = DirectoryWatcher::start(&dir.0, sender).unwrap_or_else(|error| panic!("{error}"));
    std::thread::sleep(Duration::from_millis(100));

    let started = Instant::now();
    watcher
        .stop()
        .unwrap_or_else(|error| panic!("stop: {error}"));

    assert!(
        started.elapsed() < Duration::from_secs(2),
        "stop took {:?}",
        started.elapsed()
    );
    assert_eq!(
        receiver.recv_timeout(Duration::from_millis(100)).err(),
        Some(RecvTimeoutError::Disconnected)
    );
}

#[test]
fn a_missing_folder_cannot_be_watched() {
    let dir = TempDir::new("missing");
    let (sender, _receiver) = sync_channel(4);

    assert!(DirectoryWatcher::start(&dir.0.join("absent"), sender).is_err());
}

fn create(path: &Path) {
    fs::File::create(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
}

/// Writes probe files until the watcher reports one. Changes made before
/// its first call to Windows are not recorded, so a test that needs every
/// later change to count must first know that the watcher listens.
fn prove_listening(folder: &Path, receiver: &Receiver<DirectoryChange>) {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut probe = 0_u32;
    while Instant::now() < deadline {
        create(&folder.join(format!("probe-{probe}.log")));
        probe += 1;
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(DirectoryChange::Changed(_) | DirectoryChange::Overflow) => return,
            Ok(DirectoryChange::Failed(error)) => panic!("watching failed: {error}"),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => panic!("the watcher ended"),
        }
    }
    panic!("the watcher reported no probe within five seconds");
}

/// Writes 50 files into `folder` while nobody receives.
fn burst(folder: &Path) -> HashSet<OsString> {
    (0..50)
        .map(|index| {
            let name = format!("burst-{index}.log");
            create(&folder.join(&name));
            OsString::from(name)
        })
        .collect()
}

#[test]
fn nothing_is_lost_silently_when_the_channel_is_full() {
    let dir = TempDir::new("full");
    let (sender, receiver) = sync_channel(1);
    let watcher = DirectoryWatcher::start(&dir.0, sender).unwrap_or_else(|error| panic!("{error}"));
    prove_listening(&dir.0, &receiver);

    let mut missing = burst(&dir.0);
    // Let the watcher meet the full channel before anything is received.
    std::thread::sleep(Duration::from_millis(300));

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut overflowed = false;
    while !overflowed && !missing.is_empty() {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            break;
        };
        match receiver.recv_timeout(left) {
            Ok(DirectoryChange::Changed(name)) => {
                missing.remove(&name);
            }
            Ok(DirectoryChange::Overflow) => overflowed = true,
            Ok(DirectoryChange::Failed(error)) => panic!("watching failed: {error}"),
            Err(_) => break,
        }
    }

    assert!(
        overflowed || missing.is_empty(),
        "{} changes were neither delivered nor reported as an overflow",
        missing.len()
    );
    watcher
        .stop()
        .unwrap_or_else(|error| panic!("stop: {error}"));
}

#[test]
fn stopping_ends_a_watcher_that_waits_for_room() {
    let dir = TempDir::new("stop-full");
    let (sender, receiver) = sync_channel(1);
    let watcher = DirectoryWatcher::start(&dir.0, sender).unwrap_or_else(|error| panic!("{error}"));
    prove_listening(&dir.0, &receiver);
    burst(&dir.0);
    std::thread::sleep(Duration::from_millis(300));

    let started = Instant::now();
    watcher
        .stop()
        .unwrap_or_else(|error| panic!("stop: {error}"));

    assert!(
        started.elapsed() < Duration::from_secs(2),
        "stop took {:?}",
        started.elapsed()
    );
    drop(receiver);
}

#[test]
fn a_failure_is_reported_when_the_channel_is_full() {
    let dir = TempDir::new("failed-full");
    let watched = dir.0.join("watched");
    fs::create_dir(&watched).unwrap_or_else(|error| panic!("{error}"));
    let (sender, receiver) = sync_channel(1);
    let watcher =
        DirectoryWatcher::start(&watched, sender).unwrap_or_else(|error| panic!("{error}"));
    prove_listening(&watched, &receiver);
    create(&watched.join("a.log"));
    create(&watched.join("b.log"));

    fs::remove_dir_all(&watched).unwrap_or_else(|error| panic!("{error}"));
    std::thread::sleep(Duration::from_millis(300));

    // Receive slowly, so that the channel is full again when the watcher
    // finds the folder gone.
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut failed = false;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match receiver.recv_timeout(left) {
            Ok(DirectoryChange::Failed(_)) => failed = true,
            Ok(_) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => break,
        }
    }

    assert!(failed, "the failure of the deleted folder was lost");
    watcher
        .stop()
        .unwrap_or_else(|error| panic!("stop: {error}"));
}
