//! The validated, provisional retry policy.

use logsy_io::{
    DEFAULT_MAX_RETRY_ATTEMPTS, DEFAULT_RETRY_INITIAL_DELAY, DEFAULT_RETRY_MAX_DELAY,
    MAX_RETRY_ATTEMPTS_CEILING, MAX_RETRY_DELAY_CEILING, MIN_RETRY_DELAY_FLOOR, RetryPolicy,
};

use crate::support::ms;

#[test]
fn the_defaults_are_the_documented_provisional_values() {
    let policy = RetryPolicy::default();
    assert_eq!(policy.initial_delay(), DEFAULT_RETRY_INITIAL_DELAY);
    assert_eq!(policy.max_delay(), DEFAULT_RETRY_MAX_DELAY);
    assert_eq!(policy.max_attempts(), DEFAULT_MAX_RETRY_ATTEMPTS);
    assert_eq!(DEFAULT_RETRY_INITIAL_DELAY, ms(1_000));
    assert_eq!(DEFAULT_RETRY_MAX_DELAY, ms(30_000));
    assert_eq!(DEFAULT_MAX_RETRY_ATTEMPTS, 5);
}

#[test]
fn the_policy_is_validated() {
    let new = RetryPolicy::new;
    assert!(new(MIN_RETRY_DELAY_FLOOR, MIN_RETRY_DELAY_FLOOR, 1).is_ok());
    assert!(
        new(
            MAX_RETRY_DELAY_CEILING,
            MAX_RETRY_DELAY_CEILING,
            MAX_RETRY_ATTEMPTS_CEILING
        )
        .is_ok()
    );
    assert!(new(ms(5), ms(1000), 3).is_err());
    assert!(new(ms(1000), ms(500), 3).is_err());
    assert!(new(ms(1000), MAX_RETRY_DELAY_CEILING + ms(1), 3).is_err());
    assert!(new(ms(1000), ms(2000), 0).is_err());
    assert!(new(ms(1000), ms(2000), MAX_RETRY_ATTEMPTS_CEILING + 1).is_err());
}

#[test]
fn delays_double_from_the_first_and_stop_at_the_maximum() {
    let policy = RetryPolicy::new(ms(1000), ms(5000), 10).expect("valid");
    let delays: Vec<_> = (1..=6)
        .map(|failures| policy.delay_after(failures))
        .collect();
    assert_eq!(
        delays,
        vec![ms(1000), ms(2000), ms(4000), ms(5000), ms(5000), ms(5000)]
    );
    assert_eq!(policy.delay_after(u32::MAX), ms(5000));
}
