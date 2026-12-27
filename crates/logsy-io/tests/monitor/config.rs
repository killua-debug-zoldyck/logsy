//! Polling limits are validated provisional constants.

use std::time::Duration;

use logsy_io::{
    DEFAULT_MAX_POLL_INTERVAL, DEFAULT_MAX_POLLS_PER_RECONCILE, DEFAULT_MIN_POLL_INTERVAL,
    MAX_POLL_INTERVAL_CEILING, MIN_POLL_INTERVAL_FLOOR, PollConfig,
};

use crate::support::ms;

#[test]
fn defaults_are_valid() {
    let config = PollConfig::default();

    assert_eq!(config.min_interval(), DEFAULT_MIN_POLL_INTERVAL);
    assert_eq!(config.max_interval(), DEFAULT_MAX_POLL_INTERVAL);
    assert_eq!(
        config.max_polls_per_reconcile(),
        DEFAULT_MAX_POLLS_PER_RECONCILE
    );
    assert_eq!(
        PollConfig::new(
            DEFAULT_MIN_POLL_INTERVAL,
            DEFAULT_MAX_POLL_INTERVAL,
            DEFAULT_MAX_POLLS_PER_RECONCILE
        ),
        Ok(config)
    );
}

#[test]
fn out_of_range_values_are_rejected() {
    let below_floor = MIN_POLL_INTERVAL_FLOOR - Duration::from_millis(1);
    assert!(
        PollConfig::new(below_floor, ms(1000), 8).is_err(),
        "too frequent"
    );
    assert!(
        PollConfig::new(ms(500), ms(100), 8).is_err(),
        "max below min"
    );
    assert!(
        PollConfig::new(ms(100), MAX_POLL_INTERVAL_CEILING + ms(1), 8).is_err(),
        "max too long"
    );
    assert!(PollConfig::new(ms(100), ms(800), 0).is_err(), "no reads");
    assert!(PollConfig::new(MIN_POLL_INTERVAL_FLOOR, MAX_POLL_INTERVAL_CEILING, 1).is_ok());
}
