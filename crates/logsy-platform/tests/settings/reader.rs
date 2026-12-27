//! The preferences of the log reader, new in schema version 2.

use std::fs;
use std::num::NonZeroU64;

use logsy_platform::{
    MAX_FONT_NAME_CHARS, SETTINGS_SCHEMA_VERSION, Settings, SettingsError, SettingsOrigin,
    load_settings, save_settings,
};

use crate::support::{Folder, every_preference, must, unusable};

fn reader(font: &str, size: u64, gap: u64, wrap: bool) -> Settings {
    Settings {
        log_font: Some(font.to_owned()),
        log_font_size: NonZeroU64::new(size),
        line_gap: Some(gap),
        wrap_lines: Some(wrap),
        ..Settings::default()
    }
}

#[test]
fn reader_preferences_are_written_in_their_own_table() {
    let folder = Folder::new();
    let path = folder.settings();
    must(save_settings(&path, &reader("Cascadia Mono", 12, 0, true)));
    assert_eq!(SETTINGS_SCHEMA_VERSION, 2);
    assert_eq!(
        must(fs::read_to_string(&path)),
        "schema_version = 2\n\n[reader]\nlog_font = \"Cascadia Mono\"\nfont_size = 12\nline_gap \
         = 0\nwrap = true\n"
    );
    assert_eq!(
        load_settings(&path).settings,
        reader("Cascadia Mono", 12, 0, true)
    );
}

#[test]
fn only_the_reader_preferences_that_were_set_are_written() {
    let folder = Folder::new();
    let path = folder.settings();
    let settings = Settings {
        wrap_lines: Some(false),
        ..Settings::default()
    };
    must(save_settings(&path, &settings));
    assert_eq!(
        must(fs::read_to_string(&path)),
        "schema_version = 2\n\n[reader]\nwrap = false\n"
    );
    assert_eq!(load_settings(&path).settings, settings);
}

#[test]
fn a_file_of_version_1_still_loads() {
    let folder = Folder::new();
    let path = folder.settings();
    must(fs::write(
        &path,
        "schema_version = 1\n[search]\nresult_cap = 9\n",
    ));
    let loaded = load_settings(&path);
    assert!(matches!(loaded.origin, SettingsOrigin::File));
    assert_eq!(loaded.settings.result_cap, NonZeroU64::new(9));
}

#[test]
fn version_1_has_no_reader_table() {
    let folder = Folder::new();
    let path = folder.settings();
    must(fs::write(
        &path,
        "schema_version = 1\n[reader]\nwrap = true\n",
    ));
    let message = unusable(&path).to_string();
    assert!(message.contains("reader"), "{message}");
}

#[test]
fn bad_reader_values_are_refused_with_their_place() {
    let folder = Folder::new();
    let path = folder.settings();
    let long_name = "M".repeat(MAX_FONT_NAME_CHARS + 1);
    for (text, key) in [
        ("font_size = 0".to_owned(), "reader.font_size"),
        ("line_gap = -1".to_owned(), "reader.line_gap"),
        ("log_font = \"\"".to_owned(), "reader.log_font"),
        (format!("log_font = \"{long_name}\""), "reader.log_font"),
        ("wrap = \"yes\"".to_owned(), "reader.wrap"),
        ("colour = 3".to_owned(), "reader.colour"),
    ] {
        must(fs::write(
            &path,
            format!("schema_version = 2\n[reader]\n{text}\n"),
        ));
        let message = unusable(&path).to_string();
        assert!(message.contains(key), "{text}: {message}");
        assert!(message.contains("line 3"), "{text}: {message}");
    }
}

#[test]
fn the_longest_font_name_loads_back_and_a_longer_one_is_not_saved() {
    let folder = Folder::new();
    let path = folder.settings();
    let longest = reader(&"é".repeat(MAX_FONT_NAME_CHARS), 14, 2, false);
    must(save_settings(&path, &longest));
    assert_eq!(load_settings(&path).settings, longest);

    for name in [String::new(), "é".repeat(MAX_FONT_NAME_CHARS + 1)] {
        let error = save_settings(&path, &reader(&name, 14, 2, false)).expect_err("refused");
        let message = error.to_string();
        assert!(matches!(error, SettingsError::Rejected { .. }), "{message}");
        assert!(message.contains("reader.log_font"), "{message}");
        assert_eq!(load_settings(&path).settings, longest);
    }
}

#[test]
fn every_preference_together_loads_back() {
    let folder = Folder::new();
    let path = folder.settings();
    let settings = every_preference(3);
    must(save_settings(&path, &settings));
    assert_eq!(load_settings(&path).settings, settings);
}
