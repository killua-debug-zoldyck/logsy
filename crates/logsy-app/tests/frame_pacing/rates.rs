use std::time::Duration;

use logsy_app::{
    DEFAULT_REFRESH_RATE_MILLIHERTZ, MAX_REFRESH_RATE_MILLIHERTZ, MIN_REFRESH_RATE_MILLIHERTZ,
    RefreshRate,
};

use crate::support::{Paced, must};

#[test]
fn a_rate_gives_its_period() {
    for (millihertz, nanos) in [
        (60_000, 16_666_666),
        (59_940, 16_683_350),
        (144_000, 6_944_444),
        (1_000, 1_000_000_000),
    ] {
        let rate = must(RefreshRate::from_millihertz(millihertz));
        assert_eq!(rate.period(), Duration::from_nanos(nanos));
    }
}

#[test]
fn zero_and_absurd_rates_are_refused() {
    for refused in [
        0,
        1,
        MIN_REFRESH_RATE_MILLIHERTZ - 1,
        MAX_REFRESH_RATE_MILLIHERTZ + 1,
        u32::MAX,
    ] {
        let error = RefreshRate::from_millihertz(refused).expect_err("out of range");
        assert!(error.to_string().contains(&refused.to_string()), "{error}");
    }
    for accepted in [MIN_REFRESH_RATE_MILLIHERTZ, MAX_REFRESH_RATE_MILLIHERTZ] {
        assert!(RefreshRate::from_millihertz(accepted).is_ok());
    }
}

#[test]
fn the_default_is_a_valid_rate() {
    let default = must(RefreshRate::from_millihertz(
        DEFAULT_REFRESH_RATE_MILLIHERTZ,
    ));
    assert_eq!(RefreshRate::default(), default);
}

#[test]
fn a_new_rate_applies_to_the_frame_already_waiting() {
    let mut paced = Paced::new();
    paced.pacer.set_animating(true);
    assert_eq!(paced.next(0), "draw");
    assert_eq!(paced.next(1), "at 10");
    // The window moved to a 250 Hz monitor, then to a 20 Hz one.
    let fast = must(RefreshRate::from_millihertz(250_000));
    paced.pacer.set_refresh_rate(fast);
    assert_eq!(paced.next(2), "at 4");
    let slow = must(RefreshRate::from_millihertz(20_000));
    paced.pacer.set_refresh_rate(slow);
    assert_eq!(paced.next(2), "at 50");
    assert_eq!(paced.next(50), "draw");
    assert_eq!(paced.next(51), "at 100");
}
