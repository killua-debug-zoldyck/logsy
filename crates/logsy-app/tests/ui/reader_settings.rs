//! The reader's preferences: within the ranges of the design tokens
//! whatever the settings file says, and stored only where they differ from
//! the defaults.

use std::num::NonZeroU64;

use logsy_app::ui::{ReaderSettings, sizes};
use logsy_platform::Settings;

fn from_file(size: u64, gap: u64) -> ReaderSettings {
    ReaderSettings::from_settings(&Settings {
        log_font_size: NonZeroU64::new(size),
        line_gap: Some(gap),
        ..Settings::default()
    })
}

#[test]
fn without_settings_the_tokens_give_the_defaults() {
    for reader in [
        ReaderSettings::default(),
        ReaderSettings::from_settings(&Settings::default()),
    ] {
        assert_eq!(reader.log_font(), None);
        assert_eq!(reader.font_size(), sizes::LOG_TEXT);
        assert_eq!(reader.line_gap(), sizes::LINE_GAP);
    }
    assert_eq!(sizes::LINE_GAP, 2.0, "the gap rows had before line numbers");
}

#[test]
fn values_from_the_file_are_clamped_to_the_token_ranges() {
    for (size, gap, expected) in [
        (1, 0, (sizes::LOG_TEXT_MIN, sizes::LINE_GAP_MIN)),
        (12, 5, (12.0, 5.0)),
        (
            u64::MAX,
            u64::MAX,
            (sizes::LOG_TEXT_MAX, sizes::LINE_GAP_MAX),
        ),
    ] {
        let reader = from_file(size, gap);
        assert_eq!((reader.font_size(), reader.line_gap()), expected);
    }
    assert_eq!(
        (sizes::LINE_GAP_MIN, sizes::LINE_GAP_MAX),
        (0.0, 12.0),
        "DESIGN.md"
    );
}

#[test]
fn changes_are_clamped_and_whole_pixels() {
    let mut reader = ReaderSettings::default();
    for (wanted, size) in [
        (3.0, sizes::LOG_TEXT_MIN),
        (16.4, 16.0),
        (99.0, sizes::LOG_TEXT_MAX),
        (f32::NAN, sizes::LOG_TEXT_MAX),
        (f32::NEG_INFINITY, sizes::LOG_TEXT_MIN),
    ] {
        reader.set_font_size(wanted);
        assert_eq!(reader.font_size(), size, "{wanted}");
    }
    for (wanted, gap) in [
        (-1.0, sizes::LINE_GAP_MIN),
        (3.6, 4.0),
        (40.0, sizes::LINE_GAP_MAX),
        (f32::NAN, sizes::LINE_GAP_MAX),
    ] {
        reader.set_line_gap(wanted);
        assert_eq!(reader.line_gap(), gap, "{wanted}");
    }
}

#[test]
fn only_what_differs_from_the_defaults_is_stored() {
    let mut settings = Settings {
        result_cap: NonZeroU64::new(7),
        log_font_size: NonZeroU64::new(20),
        ..Settings::default()
    };
    ReaderSettings::default().store_in(&mut settings);
    assert_eq!(
        settings,
        Settings {
            result_cap: NonZeroU64::new(7),
            ..Settings::default()
        },
        "other preferences stay; defaults are not frozen into the file"
    );

    let mut reader = ReaderSettings::default();
    reader.set_log_font(Some("Cascadia Mono".to_owned()));
    reader.set_font_size(18.0);
    reader.set_line_gap(0.0);
    reader.store_in(&mut settings);
    assert_eq!(settings.log_font.as_deref(), Some("Cascadia Mono"));
    assert_eq!(settings.log_font_size, NonZeroU64::new(18));
    assert_eq!(settings.line_gap, Some(0));
    assert_eq!(ReaderSettings::from_settings(&settings), reader);
}

#[test]
fn wrapping_is_off_by_default_and_stored_only_when_on() {
    let mut reader = ReaderSettings::default();
    assert!(!reader.wraps());
    let mut settings = Settings::default();
    reader.store_in(&mut settings);
    assert_eq!(settings.wrap_lines, None);
    reader.set_wraps(true);
    reader.store_in(&mut settings);
    assert_eq!(settings.wrap_lines, Some(true));
    assert!(ReaderSettings::from_settings(&settings).wraps());
}
