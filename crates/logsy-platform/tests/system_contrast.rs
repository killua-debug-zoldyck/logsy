//! Windows High Contrast: the setting can be read on any machine,
//! whether a contrast theme is on or not.
//!
//! Switching a theme on changes a system setting, so whether the colours are
//! those of the theme is checked by hand (ADR 0001 checklist, section A).

use logsy_platform::system_contrast;

#[test]
fn the_setting_can_be_read_and_stays_the_same() {
    let first = system_contrast().unwrap_or_else(|error| panic!("cannot read: {error}"));
    let second = system_contrast().unwrap_or_else(|error| panic!("cannot read: {error}"));
    assert_eq!(first, second);
}
