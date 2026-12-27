use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use logsy_platform::{Settings, SettingsOrigin, load_settings, save_settings};

use crate::support::{Folder, every_preference, must};

#[test]
fn the_folder_is_created_and_no_temporary_file_stays() {
    let folder = Folder::new();
    let path = folder.0.join("Logsy").join("settings.toml");
    for seed in 1..=3 {
        must(save_settings(&path, &every_preference(seed)));
    }
    let names: Vec<_> = must(fs::read_dir(folder.0.join("Logsy")))
        .map(|entry| must(entry).file_name())
        .collect();
    assert_eq!(names, ["settings.toml"]);
}

#[test]
fn a_failed_save_leaves_the_old_file_whole_and_no_temporary_file() {
    let folder = Folder::new();
    let path = folder.settings();
    let before = every_preference(1);
    must(save_settings(&path, &before));
    // Another program holds the file without sharing: it can be neither read
    // nor replaced.
    let lock = {
        use std::os::windows::fs::OpenOptionsExt;
        must(fs::OpenOptions::new().read(true).share_mode(0).open(&path))
    };

    let error = save_settings(&path, &every_preference(2)).expect_err("locked");
    assert!(error.to_string().contains("settings.toml"), "{error}");

    drop(lock);
    assert_eq!(load_settings(&path).settings, before);
    assert_eq!(folder.names(), ["settings.toml"]);
}

#[test]
fn a_file_that_cannot_be_replaced_stays_and_no_temporary_file_does() {
    let folder = Folder::new();
    let path = folder.settings();
    let before = every_preference(1);
    must(save_settings(&path, &before));
    // Readable but not deletable or replaceable: shared for reading only.
    let lock = {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        must(
            fs::OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ)
                .open(&path),
        )
    };

    assert!(save_settings(&path, &every_preference(2)).is_err());

    drop(lock);
    assert_eq!(load_settings(&path).settings, before);
    assert_eq!(folder.names(), ["settings.toml"]);
}

#[test]
fn a_reader_sees_only_whole_files_while_they_are_replaced() {
    const SAVES: u64 = 200;
    let folder = Folder::new();
    let path = folder.settings();
    must(save_settings(&path, &every_preference(1)));
    let done = AtomicBool::new(false);

    let seen = thread::scope(|scope| {
        let reader = scope.spawn(|| {
            let mut seen: Vec<Settings> = Vec::new();
            while !done.load(Ordering::Acquire) {
                let loaded = load_settings(&path);
                assert!(
                    matches!(loaded.origin, SettingsOrigin::File),
                    "{:?}",
                    loaded.origin
                );
                seen.push(loaded.settings);
            }
            seen
        });
        for seed in 1..=SAVES {
            must(save_settings(&path, &every_preference(seed)));
        }
        done.store(true, Ordering::Release);
        reader
            .join()
            .unwrap_or_else(|_| panic!("the reader failed"))
    });

    assert!(!seen.is_empty());
    for settings in seen {
        // Every preference comes from the same save.
        assert_eq!(settings.result_cap, settings.max_folder_files);
        assert_eq!(settings.result_cap, settings.max_bookmarks);
    }
}
