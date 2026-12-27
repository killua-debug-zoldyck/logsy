//! Each row knows the level word of its line.

use logsy_app::{RowLimits, RowSlot};
use logsy_parser::{LevelSearchLimit, Severity};

use crate::support::{Viewer, must};

/// The level word and its meaning for each row of the window.
fn levels(viewer: &mut Viewer) -> Vec<Option<(String, Severity)>> {
    viewer.settle();
    let window = viewer.view.window();
    let levels = window.iter().map(|slot| match slot {
        RowSlot::Read { row, .. } => row.level().map(|level| {
            let word = row.text().get(level.range.clone()).unwrap_or("outside");
            (word.to_owned(), level.severity)
        }),
        RowSlot::Waiting => panic!("a row is missing"),
    });
    levels.collect()
}

fn found(word: &str, severity: Severity) -> Option<(String, Severity)> {
    Some((word.to_owned(), severity))
}

#[test]
fn a_row_has_the_level_of_its_line() {
    let text = "12:00 [WARN] one\r\n12:00 no error found\r\n12:00 ERROR\r\n\r\n";
    let mut viewer = Viewer::new(text.as_bytes());
    let expected = [
        found("WARN", Severity::Warning),
        None,
        found("ERROR", Severity::Error),
        None,
    ];
    assert_eq!(levels(&mut viewer), expected);
}

#[test]
fn utf_16_has_levels_too() {
    let text = "\u{feff}12:00 東京 [ERROR] x\n";
    let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut viewer = Viewer::new(&bytes);
    assert_eq!(levels(&mut viewer), [found("ERROR", Severity::Error)]);
}

#[test]
fn a_word_that_is_cut_off_is_no_level() {
    let default = RowLimits::default();
    let limits = must(RowLimits::new(
        5,
        default.cache_bytes(),
        default.cache_rows(),
    ));
    let mut viewer = Viewer::with_limits(b"ERRORS\nERROR\nWARN x\nINFO text\n", limits);
    let expected = [
        None,
        found("ERROR", Severity::Error),
        found("WARN", Severity::Warning),
        found("INFO", Severity::Info),
    ];
    assert_eq!(levels(&mut viewer), expected);
}

#[test]
fn how_far_it_is_looked_for_can_be_configured() {
    let near = must(LevelSearchLimit::new(10));
    let limits = RowLimits::default().with_level_search(near);
    let mut viewer = Viewer::with_limits(b"12:00 WARN x\n12:00:00 WARN x\n", limits);
    let expected = [found("WARN", Severity::Warning), None];
    assert_eq!(levels(&mut viewer), expected);
}
