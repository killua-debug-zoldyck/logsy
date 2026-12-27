//! Ordering rules: stable tie-breaks, reordering within the window, late
//! events placed at their true time and flagged, untimed events kept.

use logsy_parser::Placement::{InOrder, OutOfOrder, Untimed};

use crate::support::{config, located, merge, source};

#[test]
fn equal_timestamps_break_ties_by_source_order_then_file_order() {
    let merged = merge(
        vec![
            source(7, &[Some(10), Some(10)]),
            source(3, &[Some(10), Some(5)]),
        ],
        config(60, 1000),
    );

    assert_eq!(
        located(&merged),
        [
            (3, 2, Some(5), InOrder),
            (7, 1, Some(10), InOrder),
            (7, 2, Some(10), InOrder),
            (3, 1, Some(10), InOrder),
        ]
    );
}

#[test]
fn ties_are_stable_whatever_the_input_lengths() {
    let a = || source(1, &[Some(1), Some(2), Some(2), Some(3)]);
    let b = || source(2, &[Some(2), Some(2)]);

    let first = located(&merge(vec![a(), b()], config(5, 1000)));
    let again = located(&merge(vec![a(), b()], config(5, 2)));

    assert_eq!(first, again);
    let lines: Vec<_> = first
        .iter()
        .map(|(source, line, ..)| (*source, *line))
        .collect();
    assert_eq!(lines, [(1, 1), (1, 2), (1, 3), (2, 1), (2, 2), (1, 4)]);
}

#[test]
fn events_out_of_order_within_the_window_are_reordered_silently() {
    let merged = merge(
        vec![source(1, &[Some(10), Some(14), Some(12), Some(15)])],
        config(5, 1000),
    );

    assert_eq!(
        located(&merged),
        [
            (1, 1, Some(10), InOrder),
            (1, 3, Some(12), InOrder),
            (1, 2, Some(14), InOrder),
            (1, 4, Some(15), InOrder),
        ]
    );
}

#[test]
fn an_event_later_than_the_window_keeps_its_true_time_and_is_flagged() {
    // Line 3 is 20 s behind line 2 with a 5 s window, so it is flagged. The
    // merge has not passed 2 s when it arrives, so it is placed exactly at
    // its true time.
    let merged = merge(
        vec![
            source(1, &[Some(1), Some(22), Some(2), Some(23)]),
            source(2, &[Some(0), Some(30)]),
        ],
        config(5, 1000),
    );

    assert_eq!(
        located(&merged),
        [
            (2, 1, Some(0), InOrder),
            (1, 1, Some(1), InOrder),
            (1, 3, Some(2), OutOfOrder),
            (1, 2, Some(22), InOrder),
            (1, 4, Some(23), InOrder),
            (2, 2, Some(30), InOrder),
        ]
    );
}

#[test]
fn a_late_event_after_the_merge_has_passed_its_time_is_still_kept_and_flagged() {
    let merged = merge(
        vec![source(
            1,
            &[Some(100), Some(110), Some(120), Some(50), Some(130)],
        )],
        config(5, 1000),
    );

    let flagged: Vec<_> = located(&merged)
        .into_iter()
        .filter(|(.., placement)| *placement == OutOfOrder)
        .collect();
    assert_eq!(flagged, [(1, 4, Some(50), OutOfOrder)]);
    assert_eq!(merged.len(), 5);
}

#[test]
fn untimed_events_follow_their_predecessor_and_leading_ones_come_first() {
    let merged = merge(
        vec![
            source(1, &[None, Some(10), None, Some(20)]),
            source(2, &[Some(15)]),
        ],
        config(5, 1000),
    );

    assert_eq!(
        located(&merged),
        [
            (1, 1, None, Untimed),
            (1, 2, Some(10), InOrder),
            (1, 3, None, Untimed),
            (2, 1, Some(15), InOrder),
            (1, 4, Some(20), InOrder),
        ]
    );
}

#[test]
fn a_full_buffer_releases_early_and_flags_what_then_arrives_late() {
    // With room for 2 events, line 1 must be released before line 3 (time
    // 1) arrives, although the 60 s window would otherwise reorder it.
    let merged = merge(vec![source(1, &[Some(5), Some(6), Some(1)])], config(60, 2));

    assert_eq!(
        located(&merged),
        [
            (1, 1, Some(5), InOrder),
            (1, 3, Some(1), OutOfOrder),
            (1, 2, Some(6), InOrder),
        ]
    );
}

#[test]
fn no_sources_and_empty_sources_merge_to_nothing() {
    assert!(merge(Vec::new(), config(5, 10)).is_empty());
    assert!(merge(vec![Vec::new(), Vec::new()], config(5, 10)).is_empty());
}
