//! The reorder window and buffer size are validated provisional constants.

use std::time::Duration;

use logsy_parser::{
    DEFAULT_MAX_BUFFERED_EVENTS, DEFAULT_REORDER_WINDOW, MAX_BUFFERED_EVENTS_CEILING,
    MAX_REORDER_WINDOW, MergeConfig, ReorderWindow,
};

#[test]
fn defaults_are_valid() {
    let config = MergeConfig::default();

    assert_eq!(config.window().duration(), DEFAULT_REORDER_WINDOW);
    assert_eq!(config.max_buffered_events(), DEFAULT_MAX_BUFFERED_EVENTS);
    assert_eq!(
        ReorderWindow::new(DEFAULT_REORDER_WINDOW).map(|window| window.duration()),
        Ok(DEFAULT_REORDER_WINDOW)
    );
}

#[test]
fn out_of_range_values_are_rejected() {
    assert!(ReorderWindow::new(MAX_REORDER_WINDOW + Duration::from_nanos(1)).is_err());
    assert!(ReorderWindow::new(Duration::ZERO).is_ok());
    let window = ReorderWindow::default();
    assert!(MergeConfig::new(window, 0).is_err());
    assert!(MergeConfig::new(window, MAX_BUFFERED_EVENTS_CEILING + 1).is_err());
    assert!(MergeConfig::new(window, 1).is_ok());
}
