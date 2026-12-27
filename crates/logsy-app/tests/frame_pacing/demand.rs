use crate::support::Paced;

#[test]
fn nothing_is_drawn_until_something_changes() {
    let mut paced = Paced::new();
    for millis in [0, 10, 5_000] {
        assert_eq!(paced.next(millis), "idle");
    }
    assert_eq!(paced.requested(5_001), "draw");
    for millis in [5_001, 5_011, 9_000] {
        assert_eq!(paced.next(millis), "idle");
    }
}

#[test]
fn a_change_after_a_pause_is_drawn_at_once() {
    let mut paced = Paced::new();
    assert_eq!(paced.requested(0), "draw");
    assert_eq!(paced.requested(500), "draw");
}

#[test]
fn a_second_change_in_the_same_period_waits_and_is_drawn_once() {
    let mut paced = Paced::new();
    assert_eq!(paced.requested(0), "draw");
    for millis in [1, 2, 9] {
        assert_eq!(paced.requested(millis), "at 10");
    }
    assert_eq!(paced.next(10), "draw");
    assert_eq!(paced.next(20), "idle");
}

#[test]
fn an_animation_draws_every_period_and_stops_when_it_ends() {
    let mut paced = Paced::new();
    paced.pacer.set_animating(true);
    let seen: Vec<_> = (0..=30).step_by(5).map(|at| paced.next(at)).collect();
    assert_eq!(
        seen,
        ["draw", "at 10", "draw", "at 20", "draw", "at 30", "draw"]
    );
    paced.pacer.set_animating(false);
    assert_eq!(paced.next(40), "idle");
}

#[test]
fn a_change_during_an_animation_costs_no_extra_frame() {
    let mut paced = Paced::new();
    paced.pacer.set_animating(true);
    assert_eq!(paced.requested(0), "draw");
    assert_eq!(paced.requested(3), "at 10");
    assert_eq!(paced.next(10), "draw");
    paced.pacer.set_animating(false);
    assert_eq!(paced.next(20), "idle");
}
