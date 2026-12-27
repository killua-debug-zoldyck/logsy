//! A source is polled at a bounded, adaptive interval: quickly while it
//! changes, backing off to the maximum while idle, and at once when a
//! notification arrives.

use std::time::Instant;

use logsy_io::PollSchedule;

use crate::support::{config, ms};

#[test]
fn a_new_source_is_due_at_once() {
    let start = Instant::now();
    let schedule = PollSchedule::new(&config(8), start);

    assert!(schedule.is_due(start));
    assert_eq!(schedule.next_due(), start);
}

#[test]
fn idle_polls_back_off_to_the_maximum_and_activity_resets() {
    let start = Instant::now();
    let mut schedule = PollSchedule::new(&config(8), start);
    let mut now = start;
    let mut waits = Vec::new();
    for _ in 0..6 {
        schedule.record(now, false);
        waits.push(schedule.next_due() - now);
        now = schedule.next_due();
    }
    assert_eq!(
        waits,
        [ms(200), ms(400), ms(800), ms(800), ms(800), ms(800)]
    );

    schedule.record(now, true);
    assert_eq!(schedule.next_due() - now, ms(100));
}

#[test]
fn polls_are_never_more_frequent_than_the_minimum() {
    let start = Instant::now();
    let mut schedule = PollSchedule::new(&config(8), start);

    schedule.record(start, true);

    assert!(!schedule.is_due(start + ms(99)));
    assert!(schedule.is_due(start + ms(100)));
}

#[test]
fn a_notification_makes_the_source_due_now() {
    let start = Instant::now();
    let mut schedule = PollSchedule::new(&config(8), start);
    schedule.record(start, false);
    let later = start + ms(10);
    assert!(!schedule.is_due(later));

    schedule.notify(later);

    assert!(schedule.is_due(later));
}
