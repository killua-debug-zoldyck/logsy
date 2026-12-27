use std::time::Duration;

use logsy_app::FrameAction;

use crate::support::Paced;

#[test]
fn a_late_wake_does_not_lower_the_average_rate() {
    let mut paced = Paced::new();
    paced.pacer.set_animating(true);
    assert_eq!(paced.next(0), "draw");
    // The thread woke 3 ms late; the next frame is still due at 20.
    assert_eq!(paced.next(13), "draw");
    assert_eq!(paced.next(14), "at 20");
    assert_eq!(paced.next(20), "draw");
}

#[test]
fn an_overrun_skips_the_missed_frames_instead_of_catching_up() {
    let mut paced = Paced::new();
    paced.pacer.set_animating(true);
    assert_eq!(paced.next(0), "draw");
    // One frame took 47 ms: four periods were missed.
    assert_eq!(paced.next(47), "draw");
    assert_eq!(paced.next(48), "at 57");
    assert_eq!(paced.next(57), "draw");
}

#[test]
fn exactly_one_missed_period_also_starts_a_new_grid() {
    let mut paced = Paced::new();
    paced.pacer.set_animating(true);
    assert_eq!(paced.next(0), "draw");
    assert_eq!(paced.next(20), "draw");
    assert_eq!(paced.next(20), "at 30");
}

#[test]
fn a_clock_that_stands_still_gives_one_frame() {
    let mut paced = Paced::new();
    paced.pacer.set_animating(true);
    assert_eq!(paced.next(7), "draw");
    for _ in 0..1_000 {
        assert_eq!(paced.requested(7), "at 17");
    }
}

#[test]
fn a_jump_forward_gives_one_frame() {
    let mut paced = Paced::new();
    paced.pacer.set_animating(true);
    assert_eq!(paced.next(0), "draw");
    // The computer slept for a day.
    let day = 86_400_000;
    assert_eq!(paced.next(day), "draw");
    assert_eq!(paced.next(day + 1), format!("at {}", day + 10));
}

#[test]
fn a_clock_that_goes_back_does_not_freeze_the_view() {
    let mut paced = Paced::new();
    paced.pacer.set_animating(true);
    assert_eq!(paced.next(60_000), "draw");
    assert_eq!(paced.next(100), "draw");
    assert_eq!(paced.next(101), "at 110");
}

#[test]
fn no_window_holds_more_frames_than_its_periods_and_one() {
    let mut paced = Paced::new();
    paced.pacer.set_animating(true);
    // Uneven polling: every 1, 2, 3, ... 7 ms, with an overrun now and then.
    let mut drawn = Vec::new();
    let mut millis = 0;
    for step in 0..4_000_u64 {
        millis += 1 + step % 7 + if step % 97 == 0 { 35 } else { 0 };
        let now = paced.at(millis);
        if paced.pacer.next_action(now) == FrameAction::Draw {
            drawn.push(now);
        }
    }
    assert!(drawn.len() > 1_000);
    for frames in 2..20 {
        for window in drawn.windows(frames) {
            let spread = window[frames - 1].duration_since(window[0]);
            // `frames` frames span at least `frames - 2` whole periods.
            let least = Duration::from_millis(10 * (frames as u64 - 2));
            assert!(spread > least, "{frames} frames in {spread:?}");
        }
    }
}
