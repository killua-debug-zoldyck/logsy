use std::fs;
use std::num::NonZeroU64;

use logsy_model::{MAX_REORDER_WINDOW_MS, MAX_RESULT_CAP};
use logsy_platform::{
    MAX_BOOKMARKS_CEILING, MAX_WALK_FILES, Settings, SettingsError, SettingsOrigin, load_settings,
    save_settings,
};

use crate::support::{Folder, every_preference, must, unusable};

#[test]
fn saved_settings_load_back_the_same() {
    let folder = Folder::new();
    let path = folder.settings();
    for settings in [
        Settings::default(),
        every_preference(1),
        every_preference(500),
        Settings {
            result_cap: None,
            ..every_preference(7)
        },
    ] {
        assert_eq!(must(save_settings(&path, &settings)).kept_aside, None);
        let loaded = load_settings(&path);
        assert!(matches!(loaded.origin, SettingsOrigin::File));
        assert_eq!(loaded.settings, settings);
    }
}

#[test]
fn the_file_is_readable_and_holds_only_what_was_set() {
    let folder = Folder::new();
    let path = folder.settings();
    let settings = Settings {
        max_folder_files: None,
        log_font: None,
        log_font_size: None,
        line_gap: None,
        wrap_lines: None,
        ..every_preference(250)
    };
    must(save_settings(&path, &settings));
    assert_eq!(
        must(fs::read_to_string(&path)),
        "schema_version = 2\n\n[search]\nresult_cap = 250\n\n[timeline]\nreorder_window_ms = \
         0\n\n[bookmarks]\nmax_bookmarks = 250\n"
    );
}

#[test]
fn a_hand_edited_file_is_read() {
    let folder = Folder::new();
    let path = folder.settings();
    must(fs::write(
        &path,
        "# my limits\r\nschema_version = 1\r\n[folders]\r\nmax_files = 2_000\r\n",
    ));
    let loaded = load_settings(&path);
    assert!(matches!(loaded.origin, SettingsOrigin::File));
    assert_eq!(
        loaded.settings.max_folder_files.map(|files| files.get()),
        Some(2_000)
    );
}

#[test]
fn values_out_of_range_are_refused_with_their_place() {
    let folder = Folder::new();
    let path = folder.settings();
    for (text, key) in [
        ("[search]\nresult_cap = 0\n", "search.result_cap"),
        ("[search]\nresult_cap = -5\n", "search.result_cap"),
        // The search's own ceiling.
        ("[search]\nresult_cap = 10000001\n", "search.result_cap"),
        (
            "[timeline]\nreorder_window_ms = -1\n",
            "timeline.reorder_window_ms",
        ),
        // The timeline merge's own ceiling, 24 hours.
        (
            "[timeline]\nreorder_window_ms = 86400001\n",
            "timeline.reorder_window_ms",
        ),
        // The folder walk's own ceiling.
        ("[folders]\nmax_files = 1000001\n", "folders.max_files"),
        (
            "[bookmarks]\nmax_bookmarks = 0\n",
            "bookmarks.max_bookmarks",
        ),
        // The bookmark list's own ceiling.
        (
            "[bookmarks]\nmax_bookmarks = 1000001\n",
            "bookmarks.max_bookmarks",
        ),
    ] {
        must(fs::write(&path, format!("schema_version = 1\n{text}")));
        let message = unusable(&path).to_string();
        assert!(message.contains(key), "{message}");
        assert!(message.contains("line 3"), "{message}");
        assert!(message.contains("settings.toml"), "{message}");
    }
}

#[test]
fn the_largest_values_allowed_load_back_the_same() {
    let folder = Folder::new();
    let path = folder.settings();
    let largest = NonZeroU64::new(i64::MAX as u64);
    let settings = Settings {
        max_folder_files: NonZeroU64::new(MAX_WALK_FILES as u64),
        result_cap: NonZeroU64::new(MAX_RESULT_CAP),
        reorder_window_ms: Some(MAX_REORDER_WINDOW_MS),
        max_bookmarks: NonZeroU64::new(MAX_BOOKMARKS_CEILING as u64),
        log_font_size: largest,
        line_gap: Some(i64::MAX as u64),
        ..Settings::default()
    };
    must(save_settings(&path, &settings));
    assert_eq!(load_settings(&path).settings, settings);
}

#[test]
fn a_value_that_would_not_load_back_is_not_saved() {
    for (settings, key) in [
        (
            Settings {
                max_folder_files: NonZeroU64::new(MAX_WALK_FILES as u64 + 1),
                ..every_preference(2)
            },
            "folders.max_files",
        ),
        (
            Settings {
                result_cap: NonZeroU64::new(MAX_RESULT_CAP + 1),
                ..every_preference(2)
            },
            "search.result_cap",
        ),
        (
            Settings {
                reorder_window_ms: Some(MAX_REORDER_WINDOW_MS + 1),
                ..every_preference(2)
            },
            "timeline.reorder_window_ms",
        ),
        (
            Settings {
                max_bookmarks: NonZeroU64::new(MAX_BOOKMARKS_CEILING as u64 + 1),
                ..every_preference(2)
            },
            "bookmarks.max_bookmarks",
        ),
    ] {
        let folder = Folder::new();
        let path = folder.settings();
        must(save_settings(&path, &every_preference(1)));

        let error = save_settings(&path, &settings).expect_err(key);

        let message = error.to_string();
        assert!(matches!(error, SettingsError::Rejected { .. }), "{message}");
        assert!(message.contains(key), "{message}");
        assert!(message.contains("must be between"), "{message}");
        assert!(message.contains("settings.toml"), "{message}");
        assert_eq!(load_settings(&path).settings, every_preference(1));
    }
}

#[test]
fn a_rejected_save_creates_and_keeps_aside_nothing() {
    let folder = Folder::new();
    let path = folder.settings();
    let settings = Settings {
        reorder_window_ms: Some(u64::MAX),
        ..Settings::default()
    };
    assert!(save_settings(&path, &settings).is_err());
    assert!(folder.names().is_empty());

    must(fs::write(&path, "damaged"));
    assert!(save_settings(&path, &settings).is_err());
    assert_eq!(folder.names(), ["settings.toml"]);
    assert_eq!(must(fs::read_to_string(&path)), "damaged");
}

/// The example in the user guide's "Bookmark limit".
#[test]
fn a_hand_written_bookmark_limit_loads() {
    let folder = Folder::new();
    let path = folder.settings();
    must(fs::write(
        &path,
        "schema_version = 2\n\n[bookmarks]\nmax_bookmarks = 50000\n",
    ));
    let loaded = load_settings(&path);
    assert!(matches!(loaded.origin, SettingsOrigin::File));
    assert_eq!(
        loaded.settings.max_bookmarks.map(NonZeroU64::get),
        Some(50_000)
    );
}

/// The examples in the user guide's "Folder, search and timeline limits".
#[test]
fn hand_written_folder_search_and_timeline_limits_load() {
    let folder = Folder::new();
    let path = folder.settings();
    must(fs::write(
        &path,
        "schema_version = 2\n\n[folders]\nmax_files = 500\n\n[search]\nresult_cap = \
         2_000_000\n\n[timeline]\nreorder_window_ms = 30_000\n",
    ));
    let loaded = load_settings(&path);
    assert!(matches!(loaded.origin, SettingsOrigin::File));
    let settings = loaded.settings;
    assert_eq!(settings.max_folder_files.map(NonZeroU64::get), Some(500));
    assert_eq!(settings.result_cap.map(NonZeroU64::get), Some(2_000_000));
    assert_eq!(settings.reorder_window_ms, Some(30_000));
}
