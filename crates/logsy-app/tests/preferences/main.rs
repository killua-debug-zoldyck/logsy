//! Preferences kept in `settings.toml` while Logsy runs: saved by a
//! task, never on the thread that draws, the last change winning. Every test
//! has its own folder; none touches the settings of the person who runs it.

use std::fmt::Display;
use std::fs;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use logsy_app::{PreferenceStore, UpdateSignal};
use logsy_platform::{Settings, SettingsOrigin, load_settings};

fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-app-preferences-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    fn settings(&self) -> PathBuf {
        self.0.join("settings.toml")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn start(place: Option<PathBuf>, settings: Settings) -> PreferenceStore {
    let signal = Arc::new(UpdateSignal::new(|| {}));
    must(PreferenceStore::start(place, settings, signal))
}

fn sized(size: u64) -> Settings {
    Settings {
        log_font_size: NonZeroU64::new(size),
        ..Settings::default()
    }
}

fn settle(store: &mut PreferenceStore) {
    let started = Instant::now();
    loop {
        store.poll();
        if !store.is_busy() {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "never saved");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_change_is_saved_and_the_last_one_wins() {
    let folder = Folder::new();
    let mut store = start(Some(folder.settings()), Settings::default());
    assert!(!store.is_busy());
    for size in 15..=20 {
        store.change(sized(size));
    }
    assert_eq!(store.settings(), &sized(20));
    settle(&mut store);
    assert_eq!(load_settings(&folder.settings()).settings, sized(20));
    assert!(store.take_messages().is_empty());

    // A change that the task has not saved yet is saved on shutdown.
    store.change(sized(11));
    must(store.shutdown());
    assert_eq!(load_settings(&folder.settings()).settings, sized(11));
}

#[test]
fn the_same_settings_again_are_not_written() {
    let folder = Folder::new();
    let mut store = start(Some(folder.settings()), sized(12));
    store.change(sized(12));
    assert!(!store.is_busy());
    must(store.shutdown());
    assert!(matches!(
        load_settings(&folder.settings()).origin,
        SettingsOrigin::Missing
    ));
}

#[test]
fn without_a_place_they_last_for_the_session_only() {
    let mut store = start(None, Settings::default());
    store.change(sized(18));
    assert!(!store.is_busy());
    assert_eq!(store.settings(), &sized(18));
    must(store.shutdown());
}

#[test]
fn a_failed_save_is_reported_and_tried_with_the_next_change() {
    let folder = Folder::new();
    // A file where the settings' folder would be.
    let blocker = folder.0.join("Logsy");
    must(fs::write(&blocker, "not a folder"));
    let mut store = start(Some(blocker.join("settings.toml")), Settings::default());
    store.change(sized(16));
    settle(&mut store);
    let messages = store.take_messages();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("settings"), "{messages:?}");

    must(fs::remove_file(&blocker));
    store.change(sized(17));
    settle(&mut store);
    assert!(store.take_messages().is_empty());
    must(store.shutdown());
    assert_eq!(
        load_settings(&blocker.join("settings.toml")).settings,
        sized(17)
    );
}
